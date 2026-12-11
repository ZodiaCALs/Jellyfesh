// A code to type elsewhere with the page where it goes (plugin API 1.5, ADR-0036; docs/ui.md,
// "Sign-in sheets"), in Jellyfesh Web: the sheet's flow runs the core's sign-in machine
// (jf_web::sources::SignIn, the wasm build, `npm run wasm`) over a plugin, here a scripted one
// with invented answers. A plugin with `[qr] code_link` is asked once per code; the step the
// sheet shows carries the page for its QR code, and a plugin that fails there only loses the QR
// code.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Jf } from '../../src/lib/core/wasm';
import type { Plugin } from '../../src/lib/plugins/host';
import { SignInFlow, type Sources } from '../../src/lib/state/sources.svelte';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

const SERVER = 'http://192.168.1.20:8096';
const PAGE = `${SERVER}/web/#/quickconnect?code=482913`;

/** jco's `flow-step` showing `code`. */
function showCode(code: string) {
  return {
    step: { tag: 'show-code', val: { code, hint: 'In Jellyfin, open Quick Connect.', expiresAtMs: BigInt(Date.now() + 600_000) } },
    state: '{"code":"482913"}',
    pollAfterMs: 200,
  };
}

/** A plugin signed in to an account, whose calls answer as `link` says. */
function scripted(link: (code: string, state: string) => unknown, codeLink = true) {
  const calls: string[] = [];
  const plugin = {
    id: 'org.jellyfesh.jellyfin',
    name: 'Jellyfin',
    needsRelay: false,
    relay: null,
    networkError: null,
    refusingService: null,
    settings: { server_url: SERVER },
    state: { enabled: true, accounts: { active: 'a1', accounts: [{ id: 'a1', name: 'demo' }] } },
    info: { allow: [{ Setting: 'server_url' }], code_link: codeLink },
    authKinds: ['Qr', 'PasswordExchange'],
    async verify() {},
    stop() {},
    async call(method: string, args: unknown[]) {
      calls.push(method);
      if (method === 'auth.begin' || method === 'auth.poll') return showCode('482 913');
      if (method === 'codeLink.link') return link(args[0] as string, args[1] as string);
      throw new Error(`unexpected call ${method}`);
    },
  };
  return { plugin: plugin as unknown as Plugin, calls };
}

let flow: SignInFlow | null = null;

afterEach(() => {
  flow?.stop();
  flow = null;
});

/** Starts a Quick Connect sign-in and waits for its code. */
async function codeStep(plugin: Plugin) {
  flow = new SignInFlow(jf as unknown as Jf, plugin, {} as Sources);
  await flow.start('Qr');
  await vi.waitFor(() => expect(flow!.view.stage).toBe('step'));
  await vi.waitFor(() => expect('ShowCode' in (flow!.view as { step: object }).step).toBe(true));
  const view = flow.view as { step: { ShowCode: { code: string; qr?: string | null } } };
  return view.step.ShowCode;
}

describe('a code to type elsewhere', () => {
  it('comes with the page where it goes, asked once per code', async () => {
    const asked: [string, string][] = [];
    const { plugin, calls } = scripted((code, state) => {
      asked.push([code, state]);
      return PAGE;
    });
    const shown = await codeStep(plugin);
    expect(shown.code).toBe('482 913');
    expect(shown.qr).toBe(PAGE);
    expect(asked).toEqual([['482 913', '{"code":"482913"}']]);
    // The next poll shows the same code: the page is kept, the plugin is not asked again.
    await vi.waitFor(() => expect(calls.filter((c) => c === 'auth.poll').length).toBeGreaterThan(0));
    await vi.waitFor(() => expect((flow!.view as { step: { ShowCode?: { qr?: string | null } } }).step.ShowCode?.qr).toBe(PAGE));
    expect(calls.filter((c) => c === 'codeLink.link')).toHaveLength(1);
  });

  it('has no QR code when the page is off the source’s server, not a web address, or not given', async () => {
    for (const answer of ['http://elsewhere.example.com/q?code=1', 'javascript:alert(1)', undefined]) {
      const { plugin } = scripted(() => answer);
      const shown = await codeStep(plugin);
      expect(shown.qr ?? null, String(answer)).toBeNull();
      flow!.stop();
    }
  });

  it('keeps the code when the plugin fails to give the page', async () => {
    const { plugin } = scripted(() => {
      throw new Error('trapped');
    });
    const shown = await codeStep(plugin);
    expect(shown.code).toBe('482 913');
    expect(shown.qr ?? null).toBeNull();
  });

  it('never asks a plugin whose manifest has no code link', async () => {
    const { plugin, calls } = scripted(() => PAGE, false);
    const shown = await codeStep(plugin);
    expect(shown.qr ?? null).toBeNull();
    expect(calls).not.toContain('codeLink.link');
  });
});
