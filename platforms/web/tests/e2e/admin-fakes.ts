// Stand-ins for what the owner's control panel (website/admin) talks to, for its end-to-end tests: a
// GitHub API with the list's branch, the repository's secrets and the workflow that deploys the Pro
// server; and a Pro server that checks each request's signature and answers as the Worker does
// (server/pro/src/admin.ts, ADR-0057 §5). Both live in the test and are reached through page.route;
// every other host is blocked. Codes, accounts, people, devices and addresses are invented; the key is
// the TEST key ([7; 32], key id 3, never a release key).

import type { Page, Route } from '@playwright/test';
import { foldName, readName } from '../../../../website/admin/accounts.js';
import * as codes from '../../../../website/admin/codes.js';
import { rightOf } from '../../../../website/admin/model.js';

/** The website as tests/mock/serve.mjs serves it. */
const SITE = `http://127.0.0.1:${process.env.MOCK_SITE_PORT ?? 4660}`;
export const ADMIN = `${SITE}/admin/`;
export const TEST_SECRET = '07'.repeat(32);
export const TEST_KEYS = codes.parsePublicKeys('3:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c')!;
export const API = 'https://api.github.com/repos/owner/jellyfesh';
/** The Pro server's address in the site's config (tests/mock/site.mjs): local, and answered only by
 * the routes below. */
export const SERVER = 'http://127.0.0.1:4661';
/** Where the deploy puts the server, and its TEST key ([5; 32], key id 1). */
export const DEPLOYED = 'https://jellyfesh-pro.example-owner.workers.dev';
export const SERVER_KEY = '1:6e7a1cdd29b0b78fd13af4c5598feff4ef2a97166e3ca6f2e4fbfccd80505bf1';

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
export const DAY = 24 * HOUR;

/** Nothing leaves this computer: any request to a host other than this one is aborted, unless a
 * test's own route answers it. The site's config names no server, unless the test says one. */
export async function blockEverything(page: Page, { server = '' } = {}) {
  await page.route(
    (url) => !['127.0.0.1', 'localhost'].includes(url.hostname),
    (route) => route.abort('blockedbyclient'),
  );
  await page.route(`${ADMIN}config.json`, async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), server_url: server } });
  });
}

export async function signIn(page: Page, { token = 'github_pat_test', secret = TEST_SECRET, remember = false } = {}) {
  await page.getByLabel('GitHub Token').fill(token);
  await page.getByLabel('Signing Key').fill(secret);
  if (remember) await page.getByLabel('Remember the Token on This Device').check();
  await page.getByRole('button', { name: 'Open', exact: true }).click();
}

// ---- GitHub --------------------------------------------------------------------------------------

/** What the token may do, as GitHub checks it (anyone may read a public repository's runs). */
export interface Permissions {
  secrets: boolean;
  actions: boolean;
}

/** A run of the workflow, as the fake steps it through a deploy. */
export interface Run {
  id: number;
  event: string;
  status: string;
  conclusion: string | null;
  at: number;
  jobs: { id: number; name: string; status: string; conclusion: string | null; steps: { name: string; status: string; conclusion: string | null }[] }[];
  annotations: Map<number, { annotation_level: string; title: string; message: string }[]>;
}

/** The repository as the fake GitHub holds it: the list's text and blob sha, and what was asked. */
export interface FakeGitHub {
  file: { text: string; sha: string } | null;
  calls: { method: string; path: string; body: any; auth: string | undefined }[];
  /** Answer the next call with this status instead (once). */
  fail: { status: number; message: string } | null;
  branchCommits: { message: string; parents: string[] }[];
  may: Permissions;
  /** The Actions secrets that are set, with their days. */
  secrets: Record<string, string>;
  /** The workflow's runs, the newest first. */
  runs: Run[];
  /** What a run that is started becomes (null: it stays running). */
  next: ((run: Run) => void) | null;
}

let shas = 0;
let runs = 7000;

const TEST_JOB = 'Test (workerd and Node, no account)';
const DEPLOY_JOB = 'Deploy to Cloudflare';
const IMAGE_JOB = 'Image for a NAS';
const DEPLOY_STEPS = [
  'Set up job',
  'Are the Cloudflare secrets set?',
  'Run actions/checkout@v7',
  'Install wrangler (the version in package-lock.json)',
  'Does Cloudflare accept the secrets?',
  'The settings the Worker gets',
  'The database (found by its name, or made)',
  'Its tables (migrations/)',
  "The server's signing key",
  'Deploy',
  'The address and key for the apps',
  'Complete job',
];

/** A run that has just begun: its tests run, its deploy waits. */
export function newRun(at = Date.now(), event = 'workflow_dispatch'): Run {
  const id = ++runs;
  return {
    id,
    event,
    status: 'in_progress',
    conclusion: null,
    at,
    jobs: [
      { id: id * 10, name: TEST_JOB, status: 'in_progress', conclusion: null, steps: [] },
      { id: id * 10 + 1, name: DEPLOY_JOB, status: 'queued', conclusion: null, steps: [] },
      { id: id * 10 + 2, name: IMAGE_JOB, status: 'queued', conclusion: null, steps: [] },
    ],
    annotations: new Map(),
  };
}

/** Its tests passed and its deploy is at step `at`. */
export function deploying(run: Run, at = 5) {
  Object.assign(run.jobs[0], { status: 'completed', conclusion: 'success' });
  Object.assign(run.jobs[1], {
    status: 'in_progress',
    steps: DEPLOY_STEPS.map((name, i) => ({ name, status: i < at ? 'completed' : i === at ? 'in_progress' : 'queued', conclusion: i < at ? 'success' : null })),
  });
}

function finish(run: Run, conclusion: string, steps: (name: string) => string) {
  Object.assign(run, { status: 'completed', conclusion });
  Object.assign(run.jobs[0], { status: 'completed', conclusion: 'success' });
  Object.assign(run.jobs[1], { status: 'completed', conclusion, steps: DEPLOY_STEPS.map((name) => ({ name, status: 'completed', conclusion: steps(name) })) });
}

/** It deployed the server, and its notice says where. */
export function deployed(run: Run, url = DEPLOYED, keys = SERVER_KEY) {
  finish(run, 'success', () => 'success');
  run.annotations.set(run.jobs[1].id, [
    { annotation_level: 'notice', title: 'Database made', message: 'The D1 database jellyfesh-pro was made on the account.' },
    { annotation_level: 'notice', title: 'Pro server deployed', message: `Address: ${url} Public key: ${keys}` },
  ]);
}

/** It found no secrets and left the deploy out. */
export function leftOut(run: Run, missing = ['CLOUDFLARE_API_TOKEN', 'CLOUDFLARE_ACCOUNT_ID']) {
  finish(run, 'success', (name) => (/^(Set up job|Are the Cloudflare|Complete job)/.test(name) ? 'success' : 'skipped'));
  run.annotations.set(run.jobs[1].id, [{ annotation_level: 'notice', title: 'Pro server not deployed', message: `Not set: ${missing.join(' ')}. Nothing was deployed.` }]);
}

/** It failed at `step`, and says why. */
export function failed(run: Run, step: string, title: string, message: string) {
  const at = DEPLOY_STEPS.indexOf(step);
  finish(run, 'failure', (name) => (DEPLOY_STEPS.indexOf(name) < at ? 'success' : name === step ? 'failure' : 'skipped'));
  run.annotations.set(run.jobs[1].id, [
    { annotation_level: 'failure', title: '.github', message: 'Process completed with exit code 1.' },
    { annotation_level: 'failure', title, message },
  ]);
}

/** The run is over for the image: it was published, GitHub keeps it private still, it was left out without
 * the public keys, or it failed. Its deploy, which has no secrets, left itself out. */
export function imaged(run: Run, how: 'published' | 'private' | 'missing' | 'failed') {
  if (run.status !== 'completed') leftOut(run);
  Object.assign(run.jobs[2], { status: 'completed', conclusion: how === 'failed' ? 'failure' : 'success' });
  if (how === 'failed') run.conclusion = 'failure';
  const image = 'ghcr.io/owner/jellyfesh-pro-server';
  const published = { annotation_level: 'notice', title: 'Pro server image published', message: `${image}:0.2.0` };
  run.annotations.set(
    run.jobs[2].id,
    {
      published: [published],
      private: [published, { annotation_level: 'warning', title: 'Pro server image is private', message: `A NAS can't pull ${image} yet. Open https://github.com/users/owner/packages/container/jellyfesh-pro-server/settings and, under Danger Zone, choose Change visibility, then Public. Once is enough.` }],
      missing: [{ annotation_level: 'notice', title: 'Pro server image not published', message: "The repository variable JF_LICENCE_PUBLIC_KEYS is not set: the server checks the list and the control panel's requests with it (docs/github.md)." }],
      failed: [{ annotation_level: 'failure', title: 'JF_LICENCE_PUBLIC_KEYS', message: 'The variable must be key-id:hex entries, as jf-licence keygen prints them' }],
    }[how],
  );
}

export async function fakeGitHub(page: Page): Promise<FakeGitHub> {
  const fake: FakeGitHub = { file: null, calls: [], fail: null, branchCommits: [], may: { secrets: true, actions: true }, secrets: {}, runs: [], next: null };
  const blobs = new Map<string, string>();
  const root = '/repos/owner/jellyfesh';
  await page.route('https://api.github.com/**', async (route: Route) => {
    const request = route.request();
    const url = new URL(request.url());
    const method = request.method();
    const body = request.postData() ? JSON.parse(request.postData()!) : null;
    const auth = request.headers().authorization;
    fake.calls.push({ method, path: url.pathname + url.search, body, auth });
    const json = (status: number, value: unknown) =>
      route.fulfill({ status, contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify(value) });
    if (fake.fail) {
      const { status, message } = fake.fail;
      fake.fail = null;
      return json(status, { message });
    }
    const path = url.pathname;
    if (method === 'GET' && path === root) return json(200, { full_name: 'owner/jellyfesh', default_branch: 'main' });
    if (path === `${root}/contents/pro-codes.json`) {
      if (method === 'GET') {
        if (!fake.file || url.searchParams.get('ref') !== 'pro-codes') return json(404, { message: 'Not Found' });
        return json(200, { type: 'file', encoding: 'base64', sha: fake.file.sha, content: Buffer.from(fake.file.text).toString('base64') });
      }
      if (method === 'PUT') {
        if (!fake.file || body.sha !== fake.file.sha) return json(409, { message: `pro-codes.json does not match ${body.sha}` });
        fake.file = { text: Buffer.from(body.content, 'base64').toString('utf8'), sha: `sha${++shas}` };
        return json(200, { content: { sha: fake.file.sha } });
      }
    }
    if (method === 'POST' && path === `${root}/git/blobs`) {
      const sha = `blob${++shas}`;
      blobs.set(sha, Buffer.from(body.content, 'base64').toString('utf8'));
      return json(201, { sha });
    }
    if (method === 'POST' && path === `${root}/git/trees`) return json(201, { sha: `tree${++shas}`, tree: body.tree });
    if (method === 'POST' && path === `${root}/git/commits`) {
      fake.branchCommits.push({ message: body.message, parents: body.parents });
      return json(201, { sha: `commit${++shas}` });
    }
    if (method === 'POST' && path === `${root}/git/refs`) {
      const blob = fake.calls.find((c) => c.path.endsWith('/git/trees'))!.body.tree[0].sha;
      fake.file = { text: blobs.get(blob)!, sha: blob };
      return json(201, { ref: body.ref });
    }
    // The set-up of the Pro server.
    if (method === 'GET' && path === `${root}/actions/secrets`) {
      if (!fake.may.secrets) return json(403, { message: 'Resource not accessible by personal access token' });
      return json(200, { total_count: 1, secrets: Object.entries(fake.secrets).map(([name, updated_at]) => ({ name, created_at: updated_at, updated_at })) });
    }
    const workflow = `${root}/actions/workflows/pro-server.yml`;
    if (method === 'GET' && path === `${workflow}/runs`) {
      return json(200, {
        total_count: fake.runs.length,
        workflow_runs: fake.runs.map((run) => ({
          id: run.id,
          event: run.event,
          status: run.status,
          conclusion: run.conclusion,
          head_branch: 'main',
          head_repository: { full_name: 'owner/Jellyfesh' },
          html_url: `https://github.com/owner/jellyfesh/actions/runs/${run.id}`,
          run_started_at: new Date(run.at).toISOString(),
          created_at: new Date(run.at).toISOString(),
        })),
      });
    }
    if (method === 'POST' && path === `${workflow}/dispatches`) {
      if (!fake.may.actions) return json(403, { message: 'Resource not accessible by personal access token' });
      const run = newRun();
      fake.runs.unshift(run);
      fake.next?.(run);
      return json(200, { workflow_run_id: run.id, html_url: `https://github.com/owner/jellyfesh/actions/runs/${run.id}` });
    }
    const jobs = new RegExp(`^${root}/actions/runs/(\\d+)/jobs$`).exec(path);
    if (method === 'GET' && jobs) {
      const run = fake.runs.find((r) => r.id === Number(jobs[1]));
      return run ? json(200, { total_count: run.jobs.length, jobs: run.jobs }) : json(404, { message: 'Not Found' });
    }
    const notes = new RegExp(`^${root}/check-runs/(\\d+)/annotations$`).exec(path);
    if (method === 'GET' && notes) {
      // GitHub gives these to no fine-grained token, but to anyone for a public repository.
      if (auth) return json(403, { message: 'Resource not accessible by personal access token' });
      const run = fake.runs.find((r) => r.jobs.some((job) => job.id === Number(notes[1])));
      return json(200, run?.annotations.get(Number(notes[1])) ?? []);
    }
    return json(404, { message: 'Not Found' });
  });
  return fake;
}

/** The list the fake GitHub holds, checked as the apps check it. */
export async function published(fake: FakeGitHub) {
  const checked = await codes.verifyList(fake.file!.text, TEST_KEYS);
  if (!checked.list) throw new Error(`the published list is refused: ${checked.error}`);
  return checked.list;
}

/** Puts a list of `entries` on the fake GitHub, signed with the TEST key. */
export async function publishList(fake: FakeGitHub, entries: any[], { version = 1, updated_ms = Date.now() - HOUR, check_at_launch = true, server = null as { url: string; keys: string } | null } = {}) {
  const key = await codes.signingKey(TEST_SECRET, 3);
  fake.file = { text: await codes.signListV2(codes.payloadTextV2({ version, updated_ms, check_at_launch, server, codes: entries }), key), sha: `sha${++shas}` };
}

/** A code's entry, its note and the code itself sealed as the panel seals them. */
export async function entry(code: string, { note = '', added = '2026-12-14', lock = true, kept = true, ...rest }: { note?: string; added?: string; lock?: boolean; kept?: boolean; devices?: number; expires_ms?: number; removed?: string } = {}) {
  const key = await codes.signingKey(TEST_SECRET, 3);
  const text = codes.normalise(code)!;
  const hash = await codes.hashCode(text);
  return {
    hash,
    ...(lock ? { lock: await codes.lockOf(text) } : {}),
    added,
    ...rest,
    ...(note ? { note: await codes.sealNote(key.noteKey, hash, note) } : {}),
    ...(kept ? { code: await codes.sealCode(key.codeKey, hash, text) } : {}),
  };
}

// ---- the Pro server ------------------------------------------------------------------------------

export interface Device {
  device: string;
  state: 'active' | 'signed_out';
  platform: string;
  os: string;
  model: string;
  app: string;
  ip: string | null;
  country: string | null;
  city: string | null;
  first_ms: number;
  last_ms: number;
  signed_out_ms: number | null;
  lock: string | null;
}

/** An account as the server keeps it. */
export interface Account {
  id: string;
  name: string;
  /** What the server makes its verifier from: here it is kept, for the tests to check. */
  key: string;
  made_by: 'owner' | 'person';
  pro: boolean;
  pro_until_ms: number | null;
  devices: number | null;
  code: string | null;
  temporary: boolean;
  blocked: boolean;
  note: string | null;
  made_ms: number;
  last_ms: number | null;
}

/** The Pro server as the fake holds it: accounts, and devices, history and daily counts by code or
 * account, and the operations asked. */
export interface FakeServer {
  accounts: Map<string, Account>;
  sign_up: string;
  /** It is from before accounts (api 2). */
  old: boolean;
  devices: Map<string, Device[]>;
  events: Map<string, any[]>;
  daily: { hash: string; day: string; platform: string; uses: number; devices: number }[];
  ops: any[];
  /** Answer every request with this status. */
  fail: number | null;
  /** What it says of itself. */
  status: Record<string, unknown>;
}

let events = 0;

export const utcDay = (ms: number) => new Date(ms).toISOString().slice(0, 10);

/** Adds an event to a code's history, the newest first. */
export function happened(server: FakeServer, hash: string, event: Record<string, unknown>) {
  const row = { id: ++events, hash, at_ms: Date.now(), device: null, detail: {}, ip: null, country: null, city: null, ...event };
  server.events.set(hash, [row, ...(server.events.get(hash) ?? [])]);
}

/** Adds a device to a code, signed in and used at `ago` ms before now. */
export function device(server: FakeServer, hash: string, given: Partial<Device> & { device: string; ago?: number; since?: number }) {
  const { ago = MINUTE, since = 10 * DAY, ...rest } = given;
  const row: Device = { state: 'active', platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.2', ip: '203.0.113.7', country: 'NZ', city: 'Wellington', first_ms: Date.now() - since, last_ms: Date.now() - ago, signed_out_ms: null, lock: null, ...rest };
  server.devices.set(hash, [...(server.devices.get(hash) ?? []), row]);
  return row;
}

/** Adds an account that `ago` ms ago was made, by default by the person who uses it. */
export function addAccount(server: FakeServer, given: Partial<Account> & { id: string; name: string; ago?: number }) {
  const { ago = 20 * DAY, ...rest } = given;
  const account: Account = { key: '', made_by: 'person', pro: false, pro_until_ms: null, devices: 3, code: null, temporary: false, blocked: false, note: null, made_ms: Date.now() - ago, last_ms: null, ...rest };
  server.accounts.set(account.id, account);
  return account;
}

const group = <T>(rows: T[], key: (row: T) => string) => {
  const found = new Map<string, T[]>();
  for (const row of rows) found.set(key(row), [...(found.get(key(row)) ?? []), row]);
  return [...found.values()];
};

/**
 * A fake Pro server at `url`: checks each admin request's signature with the owner's public key,
 * refuses a nonce seen before, and answers as the Worker does (server/pro/src/admin.ts).
 */
export async function fakeServer(page: Page, { url = SERVER, keys = SERVER_KEY, github = null as FakeGitHub | null } = {}): Promise<FakeServer> {
  const fake: FakeServer = { accounts: new Map(), sign_up: 'code', old: false, devices: new Map(), events: new Map(), daily: [], ops: [], fail: null, status: {} };
  const verifying = await crypto.subtle.importKey('raw', TEST_KEYS[0].bytes!, { name: 'Ed25519' }, false, ['verify']);
  const nonces = new Set<string>();
  await page.route(`${url}/**`, async (route: Route) => {
    const request = route.request();
    const now = Date.now();
    const json = (status: number, value: unknown) =>
      route.fulfill({ status, contentType: 'application/json', headers: { 'access-control-allow-origin': SITE }, body: JSON.stringify(value) });
    const path = new URL(request.url()).pathname;
    if (fake.fail) return json(fake.fail, { error: 'down' });
    if (request.method() === 'GET' && path === '/v1/status') {
      const list = github?.file ? (await codes.verifyList(github.file.text, TEST_KEYS)).list : null;
      return json(200, {
        server: 'jellyfesh-pro',
        api: fake.old ? 2 : 3,
        keys,
        admin: true,
        ...(fake.old ? {} : { accounts: { sign_up: fake.sign_up } }),
        list: list ? { format: list.format, version: list.version, updated_ms: list.updated_ms, check_at_launch: list.check_at_launch, codes: list.codes.length } : null,
        ...fake.status,
      });
    }
    if (request.method() !== 'POST' || path !== '/v1/admin') return json(404, { error: 'not-found' });
    const body = JSON.parse(request.postData()!);
    const valid = await crypto.subtle.verify({ name: 'Ed25519' }, verifying, codes.unhex(body.signature)!, new TextEncoder().encode(`jellyfesh pro admin v1\0${body.payload}`));
    const op = JSON.parse(body.payload);
    if (!valid || body.key_id !== 3) return json(401, { error: 'bad-signature' });
    if (nonces.has(op.nonce)) return json(401, { error: 'replayed' });
    nonces.add(op.nonce);
    fake.ops.push(op);
    const all = [...fake.devices].flatMap(([hash, list]) => list.map((row) => ({ hash, ...row })));
    const active = all.filter((row) => row.state === 'active');
    const history = [...fake.events.values()].flat().sort((a, b) => b.id - a.id);
    const refusedOf = (hash: string | null) =>
      history
        .filter((e) => e.kind === 'limit' && e.at_ms > now - 30 * DAY && (!hash || e.hash === hash) && !active.some((d) => d.hash === e.hash && d.device === e.device))
        .filter((e, i, list) => list.findIndex((other) => other.hash === e.hash && other.device === e.device) === i)
        .map(({ hash: of, device: id, at_ms, detail, ip, country, city }) => ({ hash: of, device: id, at_ms, detail, ip, country, city }));
    const daysOf = (hash: string | null, n: number) =>
      group(
        fake.daily.filter((row) => (!hash || row.hash === hash) && row.day >= utcDay(now - (n - 1) * DAY)),
        (row) => `${row.day} ${row.platform}`,
      )
        .map((rows) => ({ day: rows[0].day, platform: rows[0].platform, uses: rows.reduce((sum, r) => sum + r.uses, 0), devices: rows.reduce((sum, r) => sum + r.devices, 0) }))
        .sort((a, b) => a.day.localeCompare(b.day) || a.platform.localeCompare(b.platform));
    const countOf = (list: Device[]) => ({
      active: list.filter((d) => d.state === 'active').length,
      signed_out: list.filter((d) => d.state !== 'active').length,
      last_ms: Math.max(...list.map((d) => d.last_ms)),
    });
    const counts = [...fake.devices].filter(([hash, list]) => list.length > 0 && !fake.accounts.has(hash)).map(([hash, list]) => ({ hash, ...countOf(list) }));
    const signOut = (hash: string, which: (d: Device) => boolean = () => true) => {
      const out = (fake.devices.get(hash) ?? []).filter((d) => d.state === 'active' && which(d));
      for (const row of out) {
        Object.assign(row, { state: 'signed_out', signed_out_ms: now });
        happened(fake, hash, { kind: 'sign_out', device: row.device, detail: { platform: row.platform, os: row.os, model: row.model, app: row.app } });
      }
      return out.length;
    };
    const ranked = (rows: any[][], fields: string[]) => rows.map((r) => ({ ...Object.fromEntries(fields.map((f) => [f, r[0][f]])), active: r.length })).sort((a: any, b: any) => b.active - a.active);
    switch (op.op) {
      case 'summary':
        return json(200, { now_ms: now, codes: counts });
      case 'overview': {
        const listed = github?.file ? (await codes.verifyList(github.file.text, TEST_KEYS)).list : null;
        const open = [...fake.accounts.values()].filter((a) => !a.blocked);
        const pro = open.filter((a) => rightOf(a as any, listed?.codes.find((c: any) => c.hash === a.code) ?? null, now).pro);
        return json(200, {
          now_ms: now,
          codes: counts,
          ...(fake.old
            ? {}
            : {
                accounts: {
                  total: fake.accounts.size,
                  pro: pro.length,
                  waiting: open.filter((a) => !a.code && !pro.includes(a)).length,
                  blocked: fake.accounts.size - open.length,
                  new: [...fake.accounts.values()].filter((a) => a.made_by === 'person' && a.made_ms > now - 7 * DAY).length,
                },
              }),
          used: { active: active.length, day: active.filter((d) => d.last_ms > now - DAY).length, week: active.filter((d) => d.last_ms > now - 7 * DAY).length, month: active.filter((d) => d.last_ms > now - 30 * DAY).length },
          platforms: ranked(group(active, (d) => d.platform), ['platform']),
          versions: ranked(group(active, (d) => d.app), ['app']),
          places: ranked(group(active.filter((d) => d.country), (d) => `${d.country} ${d.city}`), ['country', 'city']),
          days: daysOf(null, 30),
          events: history.slice(0, 12),
        });
      }
      case 'sessions': {
        // Two a page, so the tests see the panel ask for the next.
        const sorted = [...all].sort((a, b) => b.last_ms - a.last_ms || b.hash.localeCompare(a.hash) || b.device.localeCompare(a.device));
        const from = op.before ? sorted.findIndex((row) => row.hash === op.before.hash && row.device === op.before.device) + 1 : 0;
        const size = 20;
        const shown = sorted.slice(from, from + size);
        const last = shown.at(-1);
        return json(200, { now_ms: now, sessions: shown, next: sorted.length > from + size ? { last_ms: last!.last_ms, hash: last!.hash, device: last!.device } : null, refused: op.before ? [] : refusedOf(null) });
      }
      case 'devices':
        return json(200, { now_ms: now, devices: [...(fake.devices.get(op.hash) ?? [])].sort((a, b) => a.state.localeCompare(b.state) || b.last_ms - a.last_ms), refused: refusedOf(op.hash) });
      case 'history': {
        const size = 20;
        const rows = history.filter((e) => (!op.hash || e.hash === op.hash) && (!op.before || e.id < op.before));
        return json(200, { now_ms: now, events: rows.slice(0, size), next: rows.length > size ? rows[size - 1].id : null });
      }
      case 'activity':
        return json(200, { now_ms: now, days: daysOf(op.hash ?? null, op.days ?? 30) });
      case 'sign_out': {
        const out = signOut(op.hash, (d) => (op.all ? !op.lock || (d.lock !== null && d.lock !== op.lock) : d.device === op.device));
        return json(200, { signed_out: out > 0, ...(op.all ? { devices: out } : {}) });
      }
      case 'log':
        happened(fake, op.hash, { kind: op.kind, detail: { from: op.from, to: op.to } });
        return json(200, { ok: true });
      case 'forget':
        fake.devices.delete(op.hash);
        fake.events.delete(op.hash);
        fake.daily = fake.daily.filter((row) => row.hash !== op.hash);
        for (const a of fake.accounts.values()) if (a.code === op.hash) a.code = null;
        return json(200, { ok: true });
    }
    if (fake.old) return json(400, { error: 'unknown-op' });
    // Accounts (ADR-0057 §5).
    if (op.op === 'accounts') {
      const shown = [...fake.accounts.values()].map(({ key: _key, ...a }) => {
        const used = fake.devices.get(a.id) ?? [];
        const count = countOf(used);
        return { ...a, active: count.active, signed_out: count.signed_out, last_ms: used.length ? Math.max(count.last_ms, a.last_ms ?? 0) : a.last_ms };
      });
      return json(200, { now_ms: now, sign_up: fake.sign_up, accounts: shown.sort((a, b) => b.made_ms - a.made_ms) });
    }
    if (op.op === 'sign_up') {
      if (!['code', 'open', 'off'].includes(op.value)) return json(400, { error: 'bad-request' });
      fake.sign_up = op.value;
      return json(200, { ok: true });
    }
    const badGift = (g: any) => typeof g.pro !== 'boolean' || (g.pro_until_ms !== null && (!g.pro || !Number.isSafeInteger(g.pro_until_ms))) || (g.devices !== null && !(Number.isInteger(g.devices) && g.devices >= 1 && g.devices <= 1000)) || (g.note !== null && typeof g.note !== 'string');
    if (op.op === 'account_add') {
      if (!/^[0-9a-f]{64}$/.test(op.id ?? '') || !/^[0-9a-f]{64}$/.test(op.key ?? '') || badGift(op)) return json(400, { error: 'bad-request' });
      const name = readName(op.name);
      if (!name) return json(400, { error: 'name' });
      if ([...fake.accounts.values()].some((a) => foldName(a.name) === foldName(name))) return json(409, { error: 'taken' });
      addAccount(fake, { id: op.id, name, key: op.key, made_by: 'owner', pro: op.pro, pro_until_ms: op.pro_until_ms, devices: op.devices, note: op.note, temporary: true, ago: 0 });
      happened(fake, op.id, { kind: 'account_added', detail: { name } });
      if (op.pro) happened(fake, op.id, { kind: 'pro_on', detail: { to: op.pro_until_ms } });
      return json(200, { ok: true });
    }
    if (!['account_set', 'account_password', 'account_forget'].includes(op.op)) return json(400, { error: 'unknown-op' });
    const account = fake.accounts.get(op.id);
    if (!account) return json(404, { error: 'unknown-account' });
    if (op.op === 'account_forget') {
      fake.accounts.delete(op.id);
      fake.devices.delete(op.id);
      fake.events.delete(op.id);
      fake.daily = fake.daily.filter((row) => row.hash !== op.id);
      return json(200, { ok: true });
    }
    if (op.op === 'account_password') {
      if (!/^[0-9a-f]{64}$/.test(op.key ?? '') || typeof op.sign_out !== 'boolean') return json(400, { error: 'bad-request' });
      Object.assign(account, { key: op.key, temporary: true });
      happened(fake, op.id, { kind: 'password', detail: { by: 'owner' } });
      return json(200, { ok: true, ...(op.sign_out ? { devices: signOut(op.id) } : {}) });
    }
    const before = { ...account };
    const after = { pro: op.pro ?? before.pro, pro_until_ms: op.pro_until_ms === undefined ? ((op.pro ?? before.pro) ? before.pro_until_ms : null) : op.pro_until_ms, devices: op.devices === undefined ? before.devices : op.devices, note: op.note === undefined ? before.note : op.note, blocked: op.blocked ?? before.blocked };
    if (badGift(after) || typeof after.blocked !== 'boolean') return json(400, { error: 'bad-request' });
    Object.assign(account, after);
    if (after.pro && !before.pro) happened(fake, op.id, { kind: 'pro_on', detail: { to: after.pro_until_ms } });
    if (!after.pro && before.pro) happened(fake, op.id, { kind: 'pro_off' });
    if (after.pro && before.pro && after.pro_until_ms !== before.pro_until_ms) happened(fake, op.id, { kind: 'expiry', detail: { from: before.pro_until_ms, to: after.pro_until_ms } });
    if (after.devices !== before.devices) happened(fake, op.id, { kind: 'limit_changed', detail: { from: before.devices, to: after.devices } });
    if (after.note !== before.note) happened(fake, op.id, { kind: 'note', detail: { from: null, to: null } });
    if (after.blocked !== before.blocked) happened(fake, op.id, { kind: after.blocked ? 'blocked' : 'unblocked' });
    return json(200, { ok: true, ...(op.blocked === true ? { devices: signOut(op.id) } : {}) });
  });
  return fake;
}

// ---- a list and a server with something in them ----------------------------------------------------

/** Six invented codes, by name. */
export const SAMPLE = {
  ana: '7K3QF-9XH2M-R4TWZ-0CBND',
  sato: 'A1B2C-D3E4F-G5H6J-K7M8N',
  kim: 'B7YQM-2XW9T-4HJ5K-N8PRS',
  noah: 'C5TZ4-WM8XQ-6GKPR-1VBDN',
  lena: 'D9FHJ-3KMNP-7QRST-VWXYZ',
  old: 'E2G4H-6JKM8-NPQR5-T7VWX',
};

/** The list and the server of a small shop: codes with and without a limit, one over it, one that
 * expires soon, one without a lock, one removed, and devices on every system. */
export async function sample(github: FakeGitHub, server: FakeServer | null, { named = false } = {}) {
  const now = Date.now();
  const end = (days: number) => Date.parse(utcDay(now + days * DAY)) + DAY;
  const made = {
    ana: await entry(SAMPLE.ana, { note: 'Ana Lima', added: '2026-12-02', devices: 3 }),
    sato: await entry(SAMPLE.sato, { note: '佐藤さん', added: '2026-12-05', devices: 2, expires_ms: end(9) }),
    kim: await entry(SAMPLE.kim, { note: 'Kim, Kickstarter backer', added: '2026-12-09', devices: 1 }),
    noah: await entry(SAMPLE.noah, { note: 'Noah (radio station)', added: '2026-12-11', expires_ms: end(200) }),
    lena: await entry(SAMPLE.lena, { note: 'Lena', added: '2026-11-20', devices: 3, removed: '2026-12-20' }),
    old: await entry(SAMPLE.old, { note: 'First tester', added: '2026-12-01', lock: false, kept: false }),
  };
  await publishList(github, Object.values(made), { version: 14, updated_ms: now - 26 * HOUR, server: named ? { url: DEPLOYED, keys: SERVER_KEY } : null });
  const hash = Object.fromEntries(Object.entries(made).map(([name, e]) => [name, e.hash])) as Record<keyof typeof SAMPLE, string>;
  if (!server) return hash;
  const id = (n: number) => n.toString(16).padStart(2, '0').repeat(16);
  const oldLock = await codes.lockOf(codes.normalise(SAMPLE.old)!);
  device(server, hash.ana, { device: id(0x1a), ago: 3 * MINUTE, since: 24 * DAY });
  device(server, hash.ana, { device: id(0x2b), platform: 'android', os: 'Android 16', model: 'Google Pixel 9', ip: '2001:db8:4f::1', ago: 5 * HOUR, since: 20 * DAY });
  device(server, hash.ana, { device: id(0x3c), platform: 'web', os: 'macOS 15.2', model: 'Firefox 146', ip: '203.0.113.7', ago: 2 * DAY, since: 12 * DAY });
  device(server, hash.sato, { device: id(0x4d), platform: 'windows', os: 'Windows 11 (10.0.26100)', model: 'Microsoft Surface Laptop 7', ip: '198.51.100.24', country: 'JP', city: 'Osaka', ago: 41 * MINUTE, since: 21 * DAY });
  device(server, hash.sato, { device: id(0x5e), platform: 'android', os: 'Android 15', model: 'Sony Xperia 1 VI', ip: '198.51.100.24', country: 'JP', city: 'Osaka', ago: 9 * HOUR, since: 18 * DAY });
  device(server, hash.kim, { device: id(0x6f), platform: 'linux', os: 'Fedora Linux 43 (Workstation Edition)', model: 'LENOVO 21CB00A2US', ip: '192.0.2.44', country: 'KR', city: 'Seoul', ago: 26 * HOUR, since: 17 * DAY });
  device(server, hash.kim, { device: id(0x71), platform: 'windows', os: 'Windows 11 (10.0.26200)', model: 'ASUS ROG Zephyrus G14', ip: '192.0.2.71', country: 'KR', city: 'Busan', ago: 2 * HOUR, since: 6 * DAY });
  device(server, hash.noah, { device: id(0x82), platform: 'macos', os: 'macOS 26.1', model: 'Mac16,10', ip: '198.51.100.90', country: 'DE', city: 'Berlin', ago: 12 * MINUTE, since: 16 * DAY });
  device(server, hash.noah, { device: id(0x93), platform: 'macos', os: 'macOS 26.1', model: 'Mac15,12', ip: '198.51.100.91', country: 'DE', city: 'Hamburg', app: '0.1.3', ago: 4 * DAY, since: 15 * DAY });
  device(server, hash.lena, { device: id(0xa4), state: 'signed_out', platform: 'windows', os: 'Windows 10 (10.0.19045)', model: 'Dell Inc. OptiPlex 7090', ip: '192.0.2.130', country: 'FR', city: 'Lyon', ago: 9 * DAY, since: 30 * DAY, signed_out_ms: now - 8 * DAY });
  device(server, hash.old, { device: id(0xb5), platform: 'linux', os: 'Debian GNU/Linux 13 (trixie)', model: '', ip: '203.0.113.200', country: 'NZ', city: 'Auckland', ago: 3 * DAY, since: 11 * DAY, lock: oldLock });
  const said = (d: Device) => ({ platform: d.platform, os: d.os, model: d.model, app: d.app });
  const of = (name: keyof typeof SAMPLE, i: number) => server.devices.get(hash[name])![i];
  const event = (name: keyof typeof SAMPLE, i: number, kind: string, ago: number) => {
    const d = of(name, i);
    happened(server, hash[name], { kind, device: d.device, detail: said(d), at_ms: now - ago, ip: d.ip, country: d.country, city: d.city });
  };
  happened(server, hash.ana, { kind: 'added', at_ms: now - 26 * DAY });
  event('ana', 0, 'sign_in', 24 * DAY);
  event('sato', 0, 'sign_in', 21 * DAY);
  event('ana', 1, 'sign_in', 20 * DAY);
  event('kim', 0, 'sign_in', 17 * DAY);
  event('noah', 0, 'sign_in', 16 * DAY);
  event('old', 0, 'sign_in', 11 * DAY);
  happened(server, hash.lena, { kind: 'removed', at_ms: now - 8 * DAY });
  event('lena', 0, 'sign_out', 8 * DAY);
  event('kim', 1, 'sign_in', 6 * DAY);
  happened(server, hash.kim, { kind: 'limit_changed', detail: { from: 2, to: 1 }, at_ms: now - 5 * DAY });
  happened(server, hash.sato, { kind: 'expiry', detail: { from: end(-20), to: end(9) }, at_ms: now - 3 * DAY });
  happened(server, hash.sato, { kind: 'limit', device: id(0xc6), detail: { platform: 'android', os: 'Android 14', model: 'samsung SM-S911B', app: '0.1.2' }, at_ms: now - 7 * HOUR, ip: '198.51.100.77', country: 'TW', city: 'Taipei' });
  // How much each code was used: more on some days than on others, and nothing before it was added.
  const uses = (name: keyof typeof SAMPLE, platform: string, most: number, days: number, seed: number, until = 0) => {
    for (let i = until; i < days; i++) {
      const n = Math.round(most * (0.5 + 0.5 * Math.sin(seed + i * 1.7)) * (i % 7 === 5 ? 0.35 : 1));
      if (n > 0) server.daily.push({ hash: hash[name], day: utcDay(now - i * DAY), platform, uses: n, devices: 1 });
    }
  };
  uses('ana', 'macos', 6, 25, 1);
  uses('ana', 'android', 4, 21, 2);
  uses('ana', 'web', 2, 13, 3);
  uses('sato', 'windows', 5, 22, 4);
  uses('sato', 'android', 3, 19, 5);
  uses('kim', 'linux', 3, 18, 6);
  uses('kim', 'windows', 4, 7, 7);
  uses('noah', 'macos', 7, 17, 8);
  uses('old', 'linux', 2, 12, 9);
  uses('lena', 'windows', 3, 40, 2.5, 9);
  return hash;
}

/** Six invented accounts beside the codes of `sample`, by name: with Pro for good, until a day and from a
 * code, one that waits for Pro, one blocked, and one whose Pro ended. Returns their ids. */
export async function sampleAccounts(server: FakeServer, hash: Record<keyof typeof SAMPLE, string>) {
  const now = Date.now();
  const end = (days: number) => Date.parse(utcDay(now + days * DAY)) + DAY;
  const id = (n: number) => n.toString(16).padStart(2, '0').repeat(32);
  const key = await codes.signingKey(TEST_SECRET, 3);
  const note = (of: string, text: string) => codes.sealNote(key.noteKey, of, text);
  const device16 = (n: number) => n.toString(16).padStart(2, '0').repeat(16);
  const ids = { mio: id(0xa1), ana: id(0xa2), taro: id(0xa3), lee: id(0xa4), zoe: id(0xa5), rui: id(0xa6) };
  addAccount(server, { id: ids.mio, name: 'mio@example.com', made_by: 'owner', pro: true, note: await note(ids.mio, 'Mio, met at the concert'), ago: 12 * DAY });
  addAccount(server, { id: ids.ana, name: 'ana.lima', code: hash.ana, ago: 6 * DAY });
  addAccount(server, { id: ids.taro, name: '山田太郎', made_by: 'owner', pro: true, pro_until_ms: end(10), devices: 2, temporary: true, note: await note(ids.taro, 'Yamada, trial'), ago: 2 * DAY });
  addAccount(server, { id: ids.lee, name: 'lee_88', ago: 3 * HOUR });
  addAccount(server, { id: ids.zoe, name: 'Zoé', blocked: true, pro: true, ago: 70 * DAY });
  addAccount(server, { id: ids.rui, name: 'rui', pro: true, pro_until_ms: end(-12), made_by: 'owner', ago: 90 * DAY });
  device(server, ids.mio, { device: device16(0xd1), platform: 'macos', os: 'macOS 26.1', model: 'Mac16,10', app: '0.2.0', ip: '198.51.100.12', country: 'JP', city: 'Kyoto', ago: 7 * MINUTE, since: 11 * DAY });
  device(server, ids.mio, { device: device16(0xd2), platform: 'android', os: 'Android 16', model: 'Google Pixel 10', app: '0.2.0', ip: '198.51.100.12', country: 'JP', city: 'Kyoto', ago: 90 * MINUTE, since: 9 * DAY });
  device(server, ids.ana, { device: device16(0xd3), platform: 'windows', os: 'Windows 11 (10.0.26200)', model: 'Microsoft Surface Pro 11', app: '0.2.0', ip: '203.0.113.7', country: 'NZ', city: 'Wellington', ago: 20 * MINUTE, since: 6 * DAY });
  device(server, ids.lee, { device: device16(0xd4), platform: 'web', os: 'Windows 11', model: 'Chrome 149', app: '0.2.0', ip: '192.0.2.9', country: 'SG', city: 'Singapore', ago: 2 * HOUR, since: 3 * HOUR });
  device(server, ids.zoe, { device: device16(0xd5), state: 'signed_out', platform: 'linux', os: 'Ubuntu 26.04', model: 'Dell XPS 13', app: '0.2.0', ip: null, country: null, city: null, ago: 44 * DAY, since: 69 * DAY, signed_out_ms: now - 30 * DAY });
  const said = (d: Device) => ({ platform: d.platform, os: d.os, model: d.model, app: d.app });
  const event = (of: string, i: number, kind: string, ago: number) => {
    const d = server.devices.get(of)![i];
    happened(server, of, { kind, device: d.device, detail: said(d), at_ms: now - ago, ip: d.ip, country: d.country, city: d.city });
  };
  happened(server, ids.zoe, { kind: 'blocked', at_ms: now - 30 * DAY });
  happened(server, ids.mio, { kind: 'account_added', detail: { name: 'mio@example.com' }, at_ms: now - 12 * DAY });
  happened(server, ids.mio, { kind: 'pro_on', detail: { to: null }, at_ms: now - 12 * DAY });
  event(ids.mio, 0, 'sign_in', 11 * DAY);
  happened(server, ids.mio, { kind: 'password', device: device16(0xd1), detail: { by: 'person' }, at_ms: now - 11 * DAY, country: 'JP', city: 'Kyoto' });
  event(ids.mio, 1, 'sign_in', 9 * DAY);
  happened(server, ids.ana, { kind: 'account_made', device: device16(0xd3), detail: { name: 'ana.lima' }, at_ms: now - 6 * DAY, country: 'NZ', city: 'Wellington' });
  happened(server, ids.ana, { kind: 'code_joined', device: device16(0xd3), detail: { code: hash.ana }, at_ms: now - 6 * DAY, country: 'NZ', city: 'Wellington' });
  event(ids.ana, 0, 'sign_in', 6 * DAY);
  happened(server, ids.taro, { kind: 'account_added', detail: { name: '山田太郎' }, at_ms: now - 2 * DAY });
  happened(server, ids.lee, { kind: 'account_made', device: device16(0xd4), detail: { name: 'lee_88' }, at_ms: now - 3 * HOUR, country: 'SG', city: 'Singapore' });
  event(ids.lee, 0, 'sign_in', 3 * HOUR);
  for (let i = 0; i < 12; i++) {
    server.daily.push({ hash: ids.mio, day: utcDay(now - i * DAY), platform: 'macos', uses: 1 + ((i * 5) % 4), devices: 1 });
    if (i % 2 === 0 && i < 10) server.daily.push({ hash: ids.mio, day: utcDay(now - i * DAY), platform: 'android', uses: 1 + (i % 3), devices: 1 });
    if (i < 7) server.daily.push({ hash: ids.ana, day: utcDay(now - i * DAY), platform: 'windows', uses: 2 + (i % 2), devices: 1 });
  }
  return ids;
}
