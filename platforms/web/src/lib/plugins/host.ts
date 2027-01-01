// The plugin host in the browser: the bundled official plugins, each in its own Web Worker
// (./worker.ts), with the native host's rules where a browser allows them (ADR-0003, ADR-0004;
// differences in docs/web.md):
//
// * a plugin's calls run one at a time, in order;
// * every call has a wall-clock budget (10 s, 30 s for login steps, 8 s for search, 5 minutes for
//   AI Sorting's `sorter.classify`): when it runs out, the worker is terminated and started afresh
//   on the next call. A trap (crash) or more than
//   64 MiB of memory after a call restarts it too. Each is a strike; three in a row turn the plugin
//   off with a visible reason. (There is no separate CPU budget: a browser cannot interrupt
//   WebAssembly except by terminating its worker.)
// * the host calls only what the manifest declares and the plugin reports, and checks every answer
//   with jf-web (jf_plugin_model::sanitize): pages cut and cleaned, stream and artwork URLs only
//   from the allowlist;
// * packages not signed with the Jellyfesh release key are unofficial (Community) plugins: off
//   while Allow Unofficial Plugins is off; it turns on after its one warning, and every unofficial
//   plugin with it, bundled or installed from a file (ADR-0033, by jf-web's `community_switch`, the
//   core's rule);
// * sign-out deletes the plugin's secrets, cookies and account whatever the plugin answers
//   (ADR-0015);
// * a source whose service refuses browsers (the core's jf_web::refusing_service, or learned from a
//   failed request) sends its requests through the relay the person set up in Settings › Sources ›
//   Relay, when there is one (./relay.ts, docs/web-relay.md); its cookies from those requests are
//   kept with its secrets, encrypted.

import type { Jf } from '../core/wasm';
import type {
  AllowRule,
  AuthKind,
  Capability,
  CommentPage,
  DownloadInfo,
  ImageRef,
  Item,
  ItemDetails,
  ItemKind,
  ItemPage,
  Look,
  Lyrics,
  Made,
  MakerPlan,
  MakeSong,
  PackageInfo,
  PlaylistPage,
  PluginError,
  Quality,
  Shelf,
  SortFacet,
  SorterPlan,
  SortSong,
  SortVerdict,
  StreamInfo,
} from '../core/types';
import {
  capabilityFromJco,
  commentsFromJco,
  detailsFromJco,
  downloadFromJco,
  facetToJco,
  imageFromJco,
  itemFromJco,
  itemToJco,
  kebab,
  lookFromJco,
  lyricsFromJco,
  madeFromJco,
  pageFromJco,
  pageRequestToJco,
  planFromJco,
  playlistPageFromJco,
  pluginErrorFromJco,
  pluginErrorText,
  qualityToJco,
  shelvesFromJco,
  songToJco,
  sorterPlanFromJco,
  sortSongToJco,
  streamFromJco,
  verdictsFromJco,
} from './convert';
import type { MakeAudio } from './imports';
import { preparePackage } from './install';
import type { CallFailure, FromWorker, ToWorker } from './protocol';
import type { RelayConfig, RelayErrorCode } from './relay';
import { type AccountsState, defaultState, type InstalledPlugin, moveSpace, type PluginState, type Store } from './storage';

/** Wall-clock budgets (ADR-0004; making lyrics, ADR-0019: half an hour). */
export const CALL_MS = 10_000;
export const LOGIN_MS = 30_000;
export const SEARCH_MS = 8_000;
export const MAKE_MS = 30 * 60_000;
/** AI Sorting's `sorter.classify` (ADR-0030: 5 minutes of wall-clock time a call). */
export const CLASSIFY_MS = 5 * 60_000;
const START_MS = 30_000;
/** The page waits this much longer than the worker's own deadline before terminating it. */
const GRACE_MS = 1_000;
const MEMORY_LIMIT = 64 * 1024 * 1024;
const STRIKES = 3;
/** The secret that keeps a plugin's cookies (no plugin secret name starts with `~`). */
const COOKIES = '~cookies';
/** Where the relay's token is kept, as a secret of this reserved id. */
const RELAY_STORE = '~relay';

/** One bundled plugin as plugins/index.json lists it. */
export interface BundledPlugin {
  id: string;
  name: string;
  version: string;
  official: boolean;
  /** From the package at build time, for the views until a worker verified it. */
  description: string | null;
  capabilities: Capability[];
  auth_kinds: AuthKind[];
  /** Settings › Extensions rather than a source of music (API 1.2; absent in older indexes). */
  extension?: boolean;
  /** Part of Jellyfesh Pro (makes lyrics or changes the look). */
  requires_pro?: boolean;
  package: string;
  module: string;
  wasm_sha256: string;
}

/** A plugin's files: bundled with the app (URLs under plugins/), or installed from a file. */
export interface PluginEntry extends BundledPlugin {
  installed: InstalledPlugin | null;
}

function bundledEntry(bundled: BundledPlugin): PluginEntry {
  return { ...bundled, installed: null };
}

function installedEntry(installed: InstalledPlugin): PluginEntry {
  const info = installed.info;
  return {
    id: info.id,
    name: info.name,
    version: info.version,
    official: info.official,
    description: info.description,
    capabilities: info.capabilities,
    auth_kinds: info.auth_kinds,
    extension: info.extension ?? false,
    requires_pro: info.requires_pro ?? false,
    package: `${info.id}.jfpkg`,
    module: 'plugin.js',
    wasm_sha256: info.wasm_sha256,
    installed,
  };
}

export type CallErrorKind =
  | 'not-installed'
  | 'disabled'
  | 'community-disabled'
  | 'not-declared'
  | 'plugin'
  | 'timeout'
  | 'crashed'
  | 'memory'
  | 'load'
  | 'invalid-response'
  /** A Jellyfesh Pro capability (making lyrics, the look) while Pro is inactive (ADR-0021). */
  | 'pro-required'
  /** The caller no longer wanted the call when its turn came (`CallOptions.stale`). */
  | 'cancelled';

/** Why a call produced no result (the native `CallError`). */
export class CallError extends Error {
  constructor(
    readonly kind: CallErrorKind,
    message: string,
    readonly plugin: PluginError | null = null,
  ) {
    super(message);
  }

  /** A limit violation: three in a row turn the plugin off. */
  get isViolation(): boolean {
    return this.kind === 'timeout' || this.kind === 'crashed' || this.kind === 'memory';
  }
}

interface Pending {
  resolve(value: unknown): void;
  reject(error: CallError): void;
  timer: ReturnType<typeof setTimeout>;
  onAudioRead?: () => void;
}

export interface CallOptions {
  wallMs?: number;
  protect?: string[];
  keystore?: boolean;
  /** `maker.make`: the song's audio for the `audio` import. */
  audio?: MakeAudio | null;
  /** The plugin read the song's audio (once per call). */
  onAudioRead?: () => void;
  /**
   * Whether the call is no longer wanted (a newer search): checked when its turn comes, and a
   * stale call answers `cancelled` without running, so it does not hold up the calls behind it
   * (a plugin runs one call at a time; ADR-0037).
   */
  stale?: () => boolean;
  /**
   * A look being tried (ADR-0046): answered while Jellyfesh Pro is off, as the page shows it only
   * while it is tried and keeping it needs Pro.
   */
  preview?: boolean;
}

/** A plugin: its package, state, worker and calls. */
export class Plugin {
  info: PackageInfo | null = null;
  /** What the plugin reports it can do now, limited to what it declares. */
  capabilities: string[] = [];
  state: PluginState;
  /** Why the worker could not start, if it could not. */
  loadError: string | null = null;
  /** The last request that found no server (origin and path), or that the relay refused, and why. */
  networkError: { url: string; kind: 'mixed-content' | 'network' | 'relay'; reason?: RelayErrorCode } | null = null;
  private worker: Worker | null = null;
  /** The worker runs the plugin (not only verified its package). */
  private running = false;
  private starting: Promise<void> | null = null;
  /** Ends the start that is on its way, when the worker is stopped meanwhile. */
  private interrupted: (() => void) | null = null;
  private seq = 0;
  private pending = new Map<number, Pending>();
  private queue: Promise<unknown> = Promise.resolve();
  private kv: [string, Uint8Array][] = [];
  private secrets: [string, string][] = [];
  /** The cookie jar of this visit (jf_web_sandbox.CookieJar JSON), for requests through the relay. */
  private cookies: string | null = null;
  /** Its rules and its voice, for checking its answers and for a sign-in; null until its package was read. */
  source: InstanceType<Jf['Source']> | null = null;
  /** Capabilities the plugin reported but its manifest does not declare (an install refuses it). */
  undeclared: string[] = [];
  /** Object URLs of an installed plugin's files, made on its first start. */
  private blobs: { packageUrl: string; moduleUrl: string; coreUrls: Record<string, string> } | null = null;

  constructor(
    readonly entry: PluginEntry,
    private readonly host: PluginHost,
    loaded: { state: PluginState | null; kv: [string, Uint8Array][]; secrets: [string, string][] },
    /** The account space of a twin (a login adding an account, or one signing out). */
    private readonly own: string | null = null,
  ) {
    this.state = loaded.state ?? defaultState(entry.official || host.allowCommunity);
    this.kv = loaded.kv;
    this.secrets = loaded.secrets.filter(([name]) => name !== COOKIES);
    this.cookies = loaded.secrets.find(([name]) => name === COOKIES)?.[1] ?? null;
  }

  /**
   * The service this plugin reaches if it does not let browsers connect to it directly (the
   * core's list, by id and allowlist), else null.
   */
  get refusingService(): string | null {
    return this.host.jf.refusing_service(this.id, JSON.stringify(this.info?.allow ?? [])) ?? null;
  }

  /** Its requests need a relay: the core knows its service refuses browsers, or a probe found so. */
  get needsRelay(): boolean {
    return this.refusingService !== null || this.state.refusesBrowsers === true;
  }

  /** The relay its requests go through now, or null (none needed, or none set up). */
  get relay(): RelayConfig | null {
    return this.needsRelay ? this.host.relay : null;
  }

  /** A probe found that the service refuses browsers: remember it, and use the relay from now on. */
  async learnRefusesBrowsers() {
    if (this.state.refusesBrowsers) return;
    this.state.refusesBrowsers = true;
    await this.save();
    this.relayChanged();
    this.host.changed();
  }

  /** Tells a running worker which relay to use now. */
  relayChanged() {
    const message: ToWorker = { type: 'relay', relay: this.relay };
    this.worker?.postMessage(message);
  }

  get id(): string {
    return this.entry.id;
  }

  get name(): string {
    return this.info?.name ?? this.entry.name;
  }

  /** Signed by the Jellyfesh release key (verified by the worker; the build's word until then). */
  get official(): boolean {
    return this.info?.official ?? this.entry.official;
  }

  /** The settings in use: stored values fitted to the schema, or the defaults. */
  get settings(): Record<string, unknown> {
    if (!this.info) return this.state.settings ?? {};
    const json = this.host.jf.effective_settings(
      JSON.stringify(this.info.settings_schema),
      this.state.settings ? JSON.stringify(this.state.settings) : undefined,
      this.info.api_version,
    );
    return JSON.parse(json);
  }

  /** Why calls are refused right now, or null. */
  get blocked(): CallError | null {
    if (this.loadError) return new CallError('load', this.loadError);
    if (!this.official && !this.host.allowCommunity) {
      return new CallError('community-disabled', 'Unofficial plugins are turned off.');
    }
    if (!this.state.enabled) {
      return new CallError('disabled', this.state.disabledReason ?? 'Turned off in Sources.');
    }
    return null;
  }

  /** Whether the manifest declares `capability` (the verified one once a worker read it). */
  declares(capability: string): boolean {
    return (this.info?.capabilities ?? this.entry.capabilities ?? []).includes(capability as never);
  }

  /** The sign-in kinds the manifest lists. */
  get authKinds(): AuthKind[] {
    return this.info?.auth_kinds ?? this.entry.auth_kinds ?? [];
  }

  /** Reads and verifies the package, without running the plugin, if that is not done yet. */
  async verify(): Promise<void> {
    if (this.info) return;
    await this.start(false);
  }

  /** Starts the worker: runs the plugin (`instantiate`), or only verifies its package. */
  async start(instantiate = true): Promise<void> {
    while (this.starting) await this.starting.catch(() => undefined);
    if (this.worker && (this.running || !instantiate)) return;
    if (this.worker) this.stop();
    this.starting = new Promise<void>((resolve, reject) => {
      const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module', name: `plugin ${this.id}` });
      this.worker = worker;
      const over = () => {
        clearTimeout(timer);
        this.interrupted = null;
      };
      const timer = setTimeout(() => {
        over();
        this.stop();
        reject(new CallError('timeout', 'The plugin did not start in time.'));
      }, START_MS);
      // Stopped before it was ready (another account became active): it will never say so.
      this.interrupted = () => {
        over();
        reject(new CallError('crashed', 'The plugin was restarted.'));
      };
      worker.onmessage = (event: MessageEvent<FromWorker>) => {
        const message = event.data;
        if (message.type === 'ready') {
          over();
          this.running = instantiate;
          this.ready(message.info, message.capabilities, instantiate);
          if (!instantiate) {
            // Verified; the worker is not needed until the plugin runs.
            this.stop();
          }
          resolve();
        } else if (message.type === 'fatal') {
          over();
          this.loadError = message.message;
          this.stop();
          reject(new CallError('load', message.message));
        } else {
          this.receive(message);
        }
      };
      worker.onerror = (event) => {
        over();
        this.loadError = event.message || 'The plugin could not be loaded.';
        this.stop();
        reject(new CallError('load', this.loadError));
      };
      const urls = this.urls();
      const init: ToWorker = {
        type: 'init',
        plugin: this.id,
        packageUrl: urls.packageUrl,
        moduleUrl: urls.moduleUrl,
        coreUrls: urls.coreUrls,
        wasmSha256: this.entry.wasm_sha256,
        settings: JSON.stringify(this.state.settings ?? {}),
        kv: this.kv,
        secrets: this.secrets,
        startMs: START_MS,
        instantiate,
        relay: this.relay,
        cookies: this.cookies,
      };
      worker.postMessage(init);
    }).finally(() => {
      this.starting = null;
    });
    return this.starting;
  }

  private ready(info: PackageInfo, reported: string[], instantiated: boolean) {
    this.info = info;
    this.loadError = null;
    if (instantiated) {
      const declared = new Set<string>(info.capabilities);
      const all = reported.map(capabilityFromJco);
      this.capabilities = all.filter((c) => declared.has(c));
      this.undeclared = all.filter((c) => !declared.has(c));
    }
    // Never changed by the person: official packages are on, unofficial ones while Allow Unofficial
    // Plugins is on (ADR-0033).
    if (!this.host.known(this.id)) this.state.enabled = info.official || this.host.allowCommunity;
    this.rebuildSource();
    this.host.changed();
  }

  private rebuildSource() {
    if (!this.info) return;
    this.source?.free();
    this.source = new this.host.jf.Source(
      this.id,
      this.info.name,
      JSON.stringify(this.info.allow),
      JSON.stringify(this.settings),
      JSON.stringify(this.info.content_policy),
      JSON.stringify(this.info.links ?? null),
    );
    this.speak();
  }

  /** What it and the host say comes in the app's language from now on, where there are words for it (API 1.8). */
  speak() {
    this.source?.speak(JSON.stringify(this.info?.messages ?? {}), this.host.language);
  }

  /** What it said, in the app's language, or as it is. */
  say(text: string): string {
    return this.source?.say(text) ?? text;
  }

  private receive(message: FromWorker) {
    switch (message.type) {
      case 'result': {
        const pending = this.pending.get(message.seq);
        if (!pending) return;
        this.pending.delete(message.seq);
        clearTimeout(pending.timer);
        if (message.memory > MEMORY_LIMIT) {
          this.stop();
          pending.reject(new CallError('memory', 'The plugin went over its memory limit.'));
        } else if (message.ok) {
          pending.resolve(message.value);
        } else {
          pending.reject(this.failure(message.error));
        }
        break;
      }
      case 'kv':
        this.kv = this.kv.filter(([k]) => k !== message.key);
        if (message.value) this.kv.push([message.key, message.value]);
        void this.host.store.setKv(this.space, message.key, message.value);
        break;
      case 'secret':
        this.secrets = this.secrets.filter(([k]) => k !== message.name);
        if (message.value !== null) this.secrets.push([message.name, message.value]);
        void this.host.store.setSecret(this.space, message.name, message.value);
        break;
      case 'log':
        this.host.log(this.id, message.level, message.message);
        break;
      case 'network-error':
        this.networkError = { url: message.url, kind: message.kind, reason: message.reason };
        break;
      case 'audio-read':
        this.pending.get(message.seq)?.onAudioRead?.();
        break;
      case 'cookies': {
        this.cookies = message.all;
        const lasting = (JSON.parse(message.persistent) as { cookies?: unknown[] }).cookies?.length ?? 0;
        void this.host.store.setSecret(this.space, COOKIES, lasting > 0 ? message.persistent : null);
        break;
      }
    }
  }

  private failure(error: CallFailure): CallError {
    if (error.kind === 'plugin') {
      const plugin = pluginErrorFromJco(error.payload);
      return new CallError('plugin', pluginErrorText(plugin), plugin);
    }
    this.stop();
    return new CallError('crashed', `The plugin crashed: ${error.message}`);
  }

  /** Terminates the worker; the next call starts a fresh one. */
  stop() {
    this.worker?.terminate();
    this.worker = null;
    this.running = false;
    this.interrupted?.();
    for (const [, pending] of this.pending) {
      clearTimeout(pending.timer);
      pending.reject(new CallError('crashed', 'The plugin was restarted.'));
    }
    this.pending.clear();
  }

  /** Where the worker reads the package and the transpiled component from. */
  private urls(): { packageUrl: string; moduleUrl: string; coreUrls: Record<string, string> | null } {
    const installed = this.entry.installed;
    if (!installed) {
      const base = new URL('plugins/', document.baseURI);
      return {
        packageUrl: new URL(this.entry.package, base).href,
        moduleUrl: new URL(this.entry.module, base).href,
        coreUrls: null,
      };
    }
    if (!this.blobs) {
      const url = (bytes: Uint8Array, type: string) => URL.createObjectURL(new Blob([bytes as BlobPart], { type }));
      this.blobs = {
        packageUrl: url(installed.package, 'application/octet-stream'),
        moduleUrl: url(installed.module, 'text/javascript'),
        coreUrls: Object.fromEntries(installed.cores.map(([name, bytes]) => [name, url(bytes, 'application/wasm')])),
      };
    }
    return this.blobs;
  }

  /** What an update keeps: the stored state, kv values and secrets. */
  get kept(): { state: PluginState; kv: [string, Uint8Array][]; secrets: [string, string][] } {
    return { state: this.state, kv: this.kv, secrets: this.cookies ? [...this.secrets, [COOKIES, this.cookies]] : this.secrets };
  }

  /** Stops the plugin for good (uninstalled or replaced) and frees its files' URLs. */
  dispose() {
    this.stop();
    this.source?.free();
    this.source = null;
    if (this.blobs) {
      URL.revokeObjectURL(this.blobs.packageUrl);
      URL.revokeObjectURL(this.blobs.moduleUrl);
      for (const url of Object.values(this.blobs.coreUrls)) URL.revokeObjectURL(url);
      this.blobs = null;
    }
  }

  /** Calls `method` (jco's `interface.function`) with jco-shaped arguments. */
  call<T>(method: string, args: unknown[], options: CallOptions = {}): Promise<T> {
    const run = async (): Promise<T> => {
      if (options.stale?.()) throw new CallError('cancelled', 'No longer wanted.');
      const blocked = this.blocked;
      if (blocked) throw blocked;
      await this.start();
      // The verified package may say otherwise than the build's index.
      const refused = this.blocked;
      if (refused) throw refused;
      const capability = capabilityOf(method);
      if (capability && !this.declares(capability)) {
        throw new CallError('not-declared', `The plugin does not declare ${capability}.`);
      }
      if (capability && PRO_CAPABILITIES.includes(capability) && !this.host.proActive && !options.preview) {
        throw new CallError('pro-required', 'This is part of Jellyfesh Pro.');
      }
      const wallMs = options.wallMs ?? CALL_MS;
      try {
        const value = await new Promise<unknown>((resolve, reject) => {
          const seq = ++this.seq;
          const timer = setTimeout(() => {
            this.pending.delete(seq);
            this.stop();
            reject(new CallError('timeout', 'The plugin did not answer in time.'));
          }, wallMs + GRACE_MS);
          this.pending.set(seq, { resolve, reject, timer, onAudioRead: options.onAudioRead });
          const message: ToWorker = {
            type: 'call',
            seq,
            method,
            args,
            wallMs,
            protect: options.protect ?? [],
            keystore: options.keystore ?? false,
            audio: options.audio ?? null,
          };
          this.worker!.postMessage(message);
        });
        await this.strike(false);
        return value as T;
      } catch (error) {
        if (error instanceof CallError && error.isViolation) await this.strike(true, error);
        throw error;
      }
    };
    const result = this.queue.then(run, run);
    this.queue = result.catch(() => undefined);
    return result;
  }

  private async strike(violation: boolean, error?: CallError) {
    if (!violation) {
      if (this.state.strikes !== 0) {
        this.state.strikes = 0;
        await this.save();
      }
      return;
    }
    this.state.strikes += 1;
    if (this.state.strikes >= STRIKES) {
      this.state.enabled = false;
      this.state.disabledReason = `Turned off after repeated problems: ${error?.message ?? 'limits'}`;
      this.stop();
    }
    await this.save();
    this.host.changed();
  }

  async save() {
    this.host.remember(this.id);
    await this.host.store.saveState(this.id, this.state);
  }

  /** Changes the settings after checking them against the schema; throws why they do not fit. */
  async setSettings(values: Record<string, unknown>) {
    if (!this.info) await this.start();
    const checked = JSON.parse(
      this.host.jf.validate_settings(JSON.stringify(this.info!.settings_schema), JSON.stringify(values), this.info!.api_version),
    ) as Record<string, unknown>;
    this.state.settings = checked;
    await this.save();
    this.rebuildSource();
    const message: ToWorker = {
      type: 'settings',
      settings: JSON.stringify(checked),
      allow: this.info!.allow as AllowRule[],
      maxRps: this.info!.max_rps,
    };
    this.worker?.postMessage(message);
    this.host.changed();
  }

  async setEnabled(enabled: boolean) {
    this.state.enabled = enabled;
    if (enabled) {
      this.state.strikes = 0;
      this.state.disabledReason = null;
    }
    await this.save();
    this.host.changed();
  }

  /**
   * Signs out: asks the plugin to revoke, then deletes its secrets and account regardless. With
   * accounts, that is the active one, and the next becomes active.
   */
  async logout() {
    const active = this.state.accounts?.active;
    if (active) {
      await this.signOutAccount(active);
      return;
    }
    try {
      if (!this.blocked && this.declares('Auth')) await this.call('auth.logout', [], { wallMs: LOGIN_MS });
    } catch {
      // The credentials go either way.
    }
    this.secrets = [];
    this.cookies = null;
    await this.host.store.forgetSecrets(this.id);
    this.state.account = null;
    await this.save();
    this.stop();
    this.host.changed();
  }

  // ---- accounts (ADR-0029 §1; the rules are jf-web's accounts::apply) --------------------------

  /** Where its kv values and secrets live: the active account's space, or the plugin's own. */
  get space(): string {
    if (this.own) return this.own;
    const active = this.state.accounts?.active;
    return active ? `${this.id}/${active}` : this.id;
  }

  /** The accounts as views list them, in the order they were added: names, never ids. */
  get accounts(): { id: string; name: string; active: boolean }[] {
    if (!this.state.accounts) return [];
    return (JSON.parse(this.host.jf.accounts_listed(JSON.stringify(this.state.accounts))) as { listed: { id: string; name: string; active: boolean }[] })
      .listed;
  }

  /** Applies an action to the accounts; the state (and the active account's name) follow. */
  private applyAccounts(action: unknown): { forget: string[]; id: string | null; ok: boolean } {
    const outcome = JSON.parse(
      this.host.jf.accounts_apply(this.state.accounts ? JSON.stringify(this.state.accounts) : '', JSON.stringify(action)),
    ) as { state: AccountsState; forget: string[]; id: string | null; ok: boolean };
    if (outcome.ok) {
      this.state.accounts = outcome.state;
      this.state.account = outcome.state.accounts.find((a) => a.id === outcome.state.active)?.name ?? null;
    }
    return outcome;
  }

  private async forgetAccounts(ids: string[]) {
    for (const id of ids) await this.host.store.forgetSpace(`${this.id}/${id}`);
  }

  /** Reads the active space's kv values and secrets; the next call starts a fresh instance. */
  private async useSpace() {
    const loaded = await this.host.store.load(this.space);
    this.kv = loaded.kv;
    this.secrets = loaded.secrets.filter(([name]) => name !== COOKIES);
    this.cookies = loaded.secrets.find(([name]) => name === COOKIES)?.[1] ?? null;
    this.stop();
  }

  /**
   * As the page opens: the sign-in of an earlier version becomes the first account (its kv values
   * and secrets move into its space), accounts a login left pending go, and the active account's
   * space is read.
   */
  async openAccounts() {
    if (!this.state.accounts && this.state.account === null) return;
    const outcome = this.applyAccounts({ Open: { legacy: this.state.accounts ? null : this.state.account } });
    if (outcome.id) await moveSpace(this.host.store, this.id, `${this.id}/${outcome.id}`);
    await this.forgetAccounts(outcome.forget);
    if (outcome.id || outcome.forget.length > 0) await this.save();
    if (this.state.accounts?.active) await this.useSpace();
  }

  /**
   * A twin of this plugin in an account's space. It shares this plugin's state (its settings, and
   * what it learns, such as a service that refuses browsers); only its kv values and secrets are
   * the account's.
   */
  private async twin(account: string): Promise<Plugin> {
    const space = `${this.id}/${account}`;
    const loaded = await this.host.store.load(space);
    const twin = new Plugin(this.entry, this.host, { state: this.state, kv: loaded.kv, secrets: loaded.secrets }, space);
    twin.info = this.info;
    return twin;
  }

  /** Makes another account active: the next call runs a fresh instance with its secrets. */
  async switchAccount(id: string): Promise<boolean> {
    if (this.state.accounts?.active === id) return true;
    if (!this.applyAccounts({ Switch: { id } }).ok) return false;
    await this.save();
    await this.useSpace();
    this.host.changed();
    return true;
  }

  /** Signs an account out: its plugin revokes what it can, in that account, then its things go. */
  async signOutAccount(id: string) {
    const wasActive = id === this.state.accounts?.active;
    const instance = wasActive ? this : await this.twin(id);
    try {
      if (!instance.blocked && instance.declares('Auth')) await instance.call('auth.logout', [], { wallMs: LOGIN_MS });
    } catch {
      // The credentials go either way.
    }
    if (instance !== this) instance.dispose();
    const outcome = this.applyAccounts({ SignOut: { id } });
    await this.forgetAccounts(outcome.forget);
    await this.save();
    if (wasActive) await this.useSpace();
    this.host.changed();
  }

  /** A login that adds an account starts: a pending account, and a twin in its empty space. */
  async beginAdd(): Promise<{ id: string; twin: Plugin }> {
    const id = this.applyAccounts('BeginAdd').id!;
    await this.save();
    return { id, twin: await this.twin(id) };
  }

  /**
   * A login ended with `Done` in the account `id`: it joins the list and becomes active (an
   * older entry of the same name goes); a login in the active account renames it.
   */
  async signedIn(id: string, name: string, twin: Plugin | null): Promise<string[]> {
    const outcome = this.applyAccounts({ SignedIn: { id, name } });
    await this.forgetAccounts(outcome.forget);
    if (twin) {
      this.kv = twin.kv;
      this.secrets = twin.secrets;
      this.cookies = twin.cookies;
      twin.dispose();
      this.stop();
    }
    await this.save();
    return outcome.forget;
  }

  /** The login adding `id` failed or was cancelled: the pending account and what it kept go. */
  async cancelAdd(id: string, twin: Plugin) {
    twin.dispose();
    const outcome = this.applyAccounts({ Cancel: { id } });
    await this.forgetAccounts(outcome.forget);
    await this.save();
  }

  // ---- calls with checked answers -------------------------------------------------------------

  private checker(): InstanceType<Jf['Source']> {
    if (!this.source) throw new CallError('load', 'The plugin is not loaded.');
    return this.source;
  }

  /** Whether the allowlist covers `url` (pages and images the plugin names). */
  allows(url: string): boolean {
    return this.source?.allows(url) ?? false;
  }

  /**
   * The https link that opens `item` in the service, filled in by the core from the manifest's
   * `[links]` (API 1.1), or null: Open in {Service}. Known once the package has been read.
   */
  link(item: Item): string | null {
    return this.source?.link(item.kind, item.id) ?? null;
  }

  /** A page of search results: of the given kinds (all when none), from `cursor` (Show More). */
  async search(
    query: string,
    limit = 50,
    wallMs = SEARCH_MS,
    kinds: ItemKind[] = [],
    cursor: string | null = null,
    stale?: () => boolean,
  ): Promise<ItemPage> {
    const filters = { kinds: kinds.map((kind) => kebab(kind)) };
    const page = await this.call('catalog.search', [query, filters, pageRequestToJco(cursor, limit)], { wallMs, stale });
    return JSON.parse(this.checker().check_page(JSON.stringify(pageFromJco(page)), limit));
  }

  /** A page of the person's liked items of `kind` on the service (API 1.3 `library`), checked. */
  async likes(kind: ItemKind, cursor: string | null, limit: number): Promise<ItemPage> {
    const page = await this.call('library.likes', [kebab(kind), pageRequestToJco(cursor, limit)]);
    return JSON.parse(this.checker().check_likes(JSON.stringify(pageFromJco(page)), kind, limit));
  }

  /** A page of the person's own and followed playlists (API 1.3 `library`), checked. */
  async playlists(cursor: string | null, limit: number): Promise<PlaylistPage> {
    const page = await this.call('library.playlists', [pageRequestToJco(cursor, limit)]);
    return JSON.parse(this.checker().check_playlists(JSON.stringify(playlistPageFromJco(page)), limit));
  }

  /** Where to fetch a song's original file (API 1.3 `download`), checked: only from the allowlist. */
  async download(item: Item): Promise<DownloadInfo> {
    const info = await this.call('download.download', [itemToJco(item), 'original']);
    try {
      return JSON.parse(this.checker().check_download(JSON.stringify(downloadFromJco(info))));
    } catch (error) {
      throw new CallError('invalid-response', (error as Error).message);
    }
  }

  async browse(node: Item | null, cursor: string | null, limit = 100): Promise<ItemPage> {
    const page = await this.call('catalog.browse', [node ? itemToJco(node) : undefined, pageRequestToJco(cursor, limit)]);
    return JSON.parse(this.checker().check_page(JSON.stringify(pageFromJco(page)), limit));
  }

  /**
   * Where the audio of `item` is at `quality`. The core fits the level to the source's levels and
   * says which export to ask (ADR-0029 §2): `streaming` (API 1.4) for a plugin that lists Hi-Res or
   * Master, else `playback`, at Lossless at most.
   */
  async resolveStream(item: Item, quality: Quality): Promise<StreamInfo> {
    const ask = JSON.parse(
      this.host.jf.stream_request(
        this.info?.api_version ?? '1.0',
        JSON.stringify(this.info?.content_policy.qualities ?? []),
        JSON.stringify(quality),
      ),
    ) as { streaming: boolean; quality: Quality };
    const method = ask.streaming ? 'streaming.resolveStream' : 'playback.resolveStream';
    const info = await this.call(method, [itemToJco(item), qualityToJco(ask.quality)]);
    try {
      return JSON.parse(this.checker().check_stream(JSON.stringify(streamFromJco(info))));
    } catch (error) {
      throw new CallError('invalid-response', (error as Error).message);
    }
  }

  async lyrics(item: Item): Promise<Lyrics | null> {
    const payload = await this.call<unknown>('lyrics.lyrics', [itemToJco(item)]);
    if (payload === undefined || payload === null) return null;
    return JSON.parse(this.checker().lyrics(JSON.stringify(lyricsFromJco(payload))));
  }

  async artwork(item: Item, size: number): Promise<ImageRef | null> {
    const image = await this.call<unknown>('artwork.artwork', [itemToJco(item), Math.min(3000, Math.max(64, size))]);
    if (image === undefined || image === null) return null;
    try {
      return JSON.parse(this.checker().check_artwork(JSON.stringify(imageFromJco(image))));
    } catch {
      return null;
    }
  }

  async recommendations(item: Item, limit = 50): Promise<ItemPage> {
    const page = await this.call('recommendations.forItem', [itemToJco(item), pageRequestToJco(null, limit)]);
    return JSON.parse(this.checker().check_page(JSON.stringify(pageFromJco(page)), limit));
  }

  /**
   * Songs like `item` (API 1.5 `similar`, for Radio), checked as the core checks them: playable
   * tracks other than `item`, each once, at most `count` (asked for 1–50).
   */
  async similar(item: Item, count: number): Promise<Item[]> {
    const asked = this.host.jf.Source.similar_count(count);
    const items = await this.call<unknown[]>('similar.similar', [itemToJco(item), asked]);
    try {
      return JSON.parse(this.checker().check_similar(JSON.stringify(items.map(itemFromJco)), item.id, asked));
    } catch (error) {
      throw new CallError('invalid-response', (error as Error).message);
    }
  }

  /** The service's suggestions for the person ("For You" on Discover). */
  async forUser(limit = 20): Promise<ItemPage> {
    const page = await this.call('recommendations.forUser', [pageRequestToJco(null, limit)]);
    return JSON.parse(this.checker().check_page(JSON.stringify(pageFromJco(page)), limit));
  }

  // ---- API 1.2 ------------------------------------------------------------------------------

  /** The plugin's own Discover shelves, checked. */
  async discover(): Promise<Shelf[]> {
    const shelves = await this.call<unknown[]>('discover.discover', [], { wallMs: 25_000 });
    return JSON.parse(this.checker().check_shelves(JSON.stringify(shelvesFromJco(shelves))));
  }

  /** An item's details, checked. */
  async details(item: Item): Promise<ItemDetails> {
    const details = await this.call('details.details', [itemToJco(item)]);
    return JSON.parse(this.checker().check_details(JSON.stringify(detailsFromJco(details))));
  }

  /** A page of comments on an item (`cursor` from the last page's `next`), checked. */
  async comments(item: Item, cursor: string | null, limit = 30): Promise<CommentPage> {
    const page = await this.call('comments.comments', [itemToJco(item), pageRequestToJco(cursor, limit)]);
    return JSON.parse(this.checker().check_comments(JSON.stringify(commentsFromJco(page))));
  }

  /** What making lyrics would do now, checked. */
  async plan(): Promise<MakerPlan> {
    const plan = await this.call('maker.plan', []);
    try {
      return JSON.parse(this.checker().check_plan(JSON.stringify(planFromJco(plan))));
    } catch (error) {
      throw new CallError('invalid-response', (error as Error).message);
    }
  }

  /** Makes synced lyrics for `song`, its audio decoded by the page; checked. */
  async make(song: MakeSong, audio: MakeAudio | null, onAudioRead?: () => void): Promise<Made> {
    const track = audio?.track ?? 1n;
    const made = await this.call('maker.make', [songToJco(song, track)], { wallMs: MAKE_MS, audio, onAudioRead });
    try {
      return JSON.parse(this.checker().check_made(JSON.stringify(madeFromJco(made))));
    } catch (error) {
      throw new CallError('invalid-response', (error as Error).message);
    }
  }

  /** Lyrics a maker made, parsed as the plugin's own lyrics are. */
  parseLyrics(payload: Made['lyrics']): Lyrics {
    return JSON.parse(this.checker().lyrics(JSON.stringify(payload)));
  }

  /** The look an appearance plugin asks for, checked. */
  async look(): Promise<Look> {
    const look = await this.call('appearance.look', []);
    return JSON.parse(this.host.jf.check_look(JSON.stringify(lookFromJco(look))));
  }

  /**
   * The look it would give with `values` (settings already checked against its schema), checked
   * (ADR-0046, a look being tried). Nothing is stored: in one call the worker tells the plugin the
   * settings, asks for its look and tells it its stored settings again. Answered while Pro is off.
   */
  async lookFor(values: Record<string, unknown>): Promise<Look> {
    const stored = JSON.stringify(this.state.settings ?? {});
    const look = await this.call('appearance.lookFor', [JSON.stringify(values), stored], { preview: true });
    return JSON.parse(this.host.jf.check_look(JSON.stringify(lookFromJco(look))));
  }

  // ---- API 1.4 ------------------------------------------------------------------------------

  /** What grouping songs would do now (AI Sorting's `sorter.plan`), checked. */
  async sorterPlan(): Promise<SorterPlan> {
    const plan = await this.call('sorter.plan', []);
    try {
      return JSON.parse(this.host.jf.check_sorter_plan(JSON.stringify(sorterPlanFromJco(plan))));
    } catch (error) {
      throw new CallError('invalid-response', (error as Error).message);
    }
  }

  /** One group per song for `facet` (`sorter.classify`, at most 64 songs a call). jf-web checks
   *  the answer against the songs sent. */
  async classify(facet: SortFacet, songs: SortSong[]): Promise<SortVerdict[]> {
    const verdicts = await this.call<unknown[]>('sorter.classify', [facetToJco(facet), songs.map(sortSongToJco)], {
      wallMs: CLASSIFY_MS,
    });
    try {
      return verdictsFromJco(verdicts);
    } catch (error) {
      throw new CallError('invalid-response', (error as Error).message);
    }
  }
}

/** Capabilities that need Jellyfesh Pro, as in the core's host. */
const PRO_CAPABILITIES = ['MakeLyrics', 'Appearance', 'SortSongs'];

/** The capability a method needs (`catalog.search` needs Search). */
function capabilityOf(method: string): string | null {
  switch (method) {
    case 'catalog.search':
      return 'Search';
    case 'catalog.browse':
      return 'Browse';
    case 'playback.resolveStream':
    case 'streaming.resolveStream':
      return 'ResolveStream';
    case 'lyrics.lyrics':
      return 'Lyrics';
    case 'artwork.artwork':
      return 'Artwork';
    case 'recommendations.forItem':
    case 'recommendations.forUser':
      return 'Recommendations';
    case 'auth.begin':
    case 'auth.poll':
    case 'auth.submit':
    case 'auth.logout':
    case 'codeLink.link':
      return 'Auth';
    case 'maker.plan':
    case 'maker.make':
      return 'MakeLyrics';
    case 'appearance.look':
    case 'appearance.lookFor':
      return 'Appearance';
    case 'discover.discover':
      return 'Discover';
    case 'details.details':
      return 'Details';
    case 'comments.comments':
      return 'Comments';
    case 'library.likes':
    case 'library.playlists':
      return 'Library';
    case 'download.download':
      return 'Download';
    case 'sorter.plan':
    case 'sorter.classify':
      return 'SortSongs';
    case 'similar.similar':
      return 'Similar';
    default:
      return null;
  }
}

/** Allow Unofficial Plugins as the page keeps it, in jf-web's shape (`jf_plugin_model::community::Switch`). */
interface CommunitySwitch {
  on: boolean;
  warning_accepted: boolean;
}

/** jf-web's answer to a change of the switch (`community_switch`). */
interface SwitchAnswer {
  switch: CommunitySwitch;
  turned_on: boolean;
  turned_off: boolean;
  warning_due: boolean;
  refusal: string | null;
}

/** The plugins (bundled with the app or installed from files) and their shared policy. */
export class PluginHost {
  /** Whether Jellyfesh Pro is active: Pro capabilities answer pro-required while it is not. */
  proActive = false;
  plugins: Plugin[] = [];
  /** Allow Unofficial Plugins is on (ADR-0033). */
  allowCommunity = false;
  /** Its one warning was accepted, once for good: turning it on asks nothing more. */
  private warningAccepted = false;
  /** The relay the person set up in Settings › Sources › Relay, or null. */
  relay: RelayConfig | null = null;
  /** The language plugins speak to the person in, where they have words for it (API 1.8). */
  language = 'en';
  private remembered = new Set<string>();
  private listeners = new Set<() => void>();
  /** The ids the app bundles. */
  private bundled = new Set<string>();
  /** Bundled plugins the person uninstalled: not loaded again (as in the native apps). */
  private declined = new Set<string>();

  constructor(
    readonly jf: Jf,
    readonly store: Store,
  ) {}

  /** The app's language changed: what plugins say comes in it from now on. */
  speak(language: string) {
    if (language === this.language) return;
    this.language = language;
    for (const plugin of this.plugins) plugin.speak();
  }

  /**
   * Loads plugins/index.json, the plugins installed from files and each plugin's stored state;
   * workers start on demand. A package installed from a file stays until the app bundles a newer
   * version of it (signed the same way), as native apps update their bundled plugins.
   */
  async load(): Promise<void> {
    await this.loadSwitch();
    this.declined = new Set((await this.store.getGlobal<string[]>('declined')) ?? []);
    const relay = await this.store.getGlobal<{ address: string }>('relay');
    const token = relay ? (await this.store.load(RELAY_STORE)).secrets.find(([name]) => name === 'token')?.[1] : undefined;
    this.relay = relay && token ? { address: relay.address, token } : null;
    let list: BundledPlugin[] = [];
    try {
      const response = await fetch(new URL('plugins/index.json', document.baseURI), { cache: 'no-cache' });
      if (response.ok) list = ((await response.json()) as { plugins: BundledPlugin[] }).plugins;
    } catch {
      // No plugins bundled (a build without them): files still play.
    }
    this.bundled = new Set(list.map((p) => p.id));
    const installed = await this.store.installed().catch(() => [] as InstalledPlugin[]);
    const entries: PluginEntry[] = [];
    for (const bundled of list) {
      const own = installed.find((p) => p.id === bundled.id);
      if (own) {
        if (own.info.official === bundled.official && this.jf.bundled_updates(own.info.version, bundled.version)) {
          await this.store.removeInstalled(own.id).catch(() => undefined);
          entries.push(bundledEntry(bundled));
        } else {
          entries.push(installedEntry(own));
        }
      } else if (!this.declined.has(bundled.id)) {
        entries.push(bundledEntry(bundled));
      }
    }
    for (const own of installed) {
      if (!this.bundled.has(own.id)) entries.push(installedEntry(own));
    }
    this.plugins = await Promise.all(
      entries.map(async (entry) => {
        const loaded = await this.store.load(entry.id);
        if (loaded.state) this.remembered.add(entry.id);
        // Sign-ins were not kept (no WebCrypto on this page): nobody is signed in any more.
        if (loaded.state && !this.store.keepsSecrets) {
          loaded.state.account = null;
          loaded.state.accounts = undefined;
        }
        const plugin = new Plugin(entry, this, loaded);
        await plugin.openAccounts();
        return plugin;
      }),
    );
    this.changed();
  }

  /**
   * Installs (or updates) a plugin from a `.jfpkg` file, as the native host does: checks the
   * package and its signature, refuses remote sources (no remote sessions in the browser,
   * ADR-0018), community packages while they are off and updates signed by another key (the
   * core's `install_refusal`), transpiles the component for this browser, starts it once and
   * checks the capabilities it reports. Official packages start on, and unofficial ones while Allow
   * Unofficial Plugins is on (ADR-0033). An update keeps the settings, account and secrets. Throws
   * why it was refused.
   */
  async install(file: File): Promise<Plugin> {
    const limit = this.jf.max_package_bytes();
    if (file.size > limit) throw new Error(`the package is larger than ${Math.round(limit / 1024 / 1024)} MiB`);
    const bytes = new Uint8Array(await file.arrayBuffer());
    const prepared = await preparePackage(bytes);
    const info = prepared.info;
    const existing = this.get(info.id);
    if (existing) await existing.verify().catch(() => undefined);
    const refusal = this.jf.install_refusal(
      JSON.stringify({ id: info.id, name: info.name, signature: info.signature, playback_mode: info.playback_mode }),
      existing?.info ? JSON.stringify(existing.info.signature) : undefined,
      this.allowCommunity,
    );
    if (refusal) throw new Error(refusal);
    const record: InstalledPlugin = {
      id: info.id,
      info,
      package: bytes,
      module: prepared.module,
      cores: prepared.cores,
      installedAt: Date.now(),
    };
    const kept = existing?.kept ?? { state: null, kv: [], secrets: [] };
    const plugin = new Plugin(installedEntry(record), this, kept);
    try {
      await plugin.start(true);
    } catch (error) {
      plugin.dispose();
      throw new Error(`the plugin failed to start: ${error instanceof Error ? error.message : String(error)}`);
    }
    if (plugin.undeclared.length > 0) {
      plugin.dispose();
      throw new Error(
        `invalid manifest: the plugin reports capability ${plugin.undeclared[0]}, which the manifest does not declare`,
      );
    }
    plugin.stop();
    await this.store.saveInstalled(record);
    existing?.dispose();
    this.plugins = existing ? this.plugins.map((p) => (p === existing ? plugin : p)) : [...this.plugins, plugin];
    if (this.declined.delete(info.id)) await this.store.setGlobal('declined', [...this.declined]);
    await plugin.save();
    this.changed();
    return plugin;
  }

  /**
   * Removes a plugin with its settings, kv values and secrets. A bundled plugin stays removed
   * (it is not loaded again) until a package for it is installed from a file.
   */
  async uninstall(plugin: Plugin) {
    plugin.dispose();
    for (const account of plugin.state.accounts?.accounts ?? []) await this.store.forgetSpace(`${plugin.id}/${account.id}`);
    await this.store.forget(plugin.id);
    if (plugin.entry.installed) await this.store.removeInstalled(plugin.id);
    if (this.bundled.has(plugin.id)) {
      this.declined.add(plugin.id);
      await this.store.setGlobal('declined', [...this.declined]);
    }
    this.remembered.delete(plugin.id);
    this.plugins = this.plugins.filter((p) => p !== plugin);
    this.changed();
  }

  get(id: string): Plugin | undefined {
    return this.plugins.find((p) => p.id === id);
  }

  known(id: string): boolean {
    return this.remembered.has(id);
  }

  /** `plugin` has stored state: its defaults no longer apply. */
  remember(plugin: string) {
    this.remembered.add(plugin);
  }

  /**
   * Keeps the relay (its address normalised by the core; null removes it), the token with the
   * secrets, and has every plugin that needs it use it from its next request on.
   */
  async setRelay(relay: RelayConfig | null) {
    this.relay = relay;
    await this.store.setGlobal('relay', relay ? { address: relay.address } : null);
    await this.store.setSecret(RELAY_STORE, 'token', relay ? relay.token : null);
    for (const plugin of this.plugins) plugin.relayChanged();
    this.changed();
  }

  /**
   * Allow Unofficial Plugins as kept (ADR-0033), by the core's rule: on only once its warning was
   * accepted, so a switch an earlier version left on (the `allowCommunity` global, without the
   * warning) comes back off until the one warning is accepted.
   */
  private async loadSwitch() {
    const kept =
      (await this.store.getGlobal<CommunitySwitch>('communitySwitch')) ??
      ({ on: (await this.store.getGlobal<boolean>('allowCommunity')) ?? false, warning_accepted: false } satisfies CommunitySwitch);
    const answer = JSON.parse(this.jf.community_switch(JSON.stringify(kept), 'restore')) as SwitchAnswer;
    this.allowCommunity = answer.switch.on;
    this.warningAccepted = answer.switch.warning_accepted;
    if (answer.turned_off) await this.store.setGlobal('communitySwitch', answer.switch);
  }

  /** Turning on Allow Unofficial Plugins shows its one warning first: until it was accepted once. */
  get communityWarning(): boolean {
    return !this.warningAccepted;
  }

  /**
   * Allow Unofficial Plugins changed, by jf-web's `community_switch` (ADR-0033): `accept` (the person
   * accepted the warning: remembered, and on), `on` (refused while the warning is due) or `off`.
   * Turned on, every unofficial plugin turns on, whichever was off; turned off, they all stop and keep
   * their accounts and settings. Answers whether the switch is on now.
   */
  async setCommunitySwitch(action: 'accept' | 'on' | 'off'): Promise<boolean> {
    const now: CommunitySwitch = { on: this.allowCommunity, warning_accepted: this.warningAccepted };
    const answer = JSON.parse(this.jf.community_switch(JSON.stringify(now), action)) as SwitchAnswer;
    if (answer.refusal) return this.allowCommunity;
    this.allowCommunity = answer.switch.on;
    this.warningAccepted = answer.switch.warning_accepted;
    await this.store.setGlobal('communitySwitch', answer.switch);
    if (answer.turned_on) {
      for (const plugin of this.plugins) {
        if (!plugin.official && !plugin.state.enabled) await plugin.setEnabled(true);
      }
    }
    this.changed();
    return this.allowCommunity;
  }

  onChange(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  changed() {
    for (const listener of this.listeners) listener();
  }

  log(plugin: string, level: string, message: string) {
    const line = `[${plugin}] ${message}`;
    if (level === 'error') console.error(line);
    else if (level === 'warn') console.warn(line);
    else if (import.meta.env.DEV) console.debug(line);
  }
}
