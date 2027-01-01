// The built file (dist/jellyfesh-pro-server.mjs, `npm run build:nas`) as a NAS runs it: a program of its
// own that starts, answers, keeps what it knows, says what keeps it from starting, and stops when it
// is told to. The list comes from a server of the test's; keys, codes and devices are the golden
// vectors'.

import { type ChildProcess, spawn } from 'node:child_process';
import { chmodSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import golden from '../../../../tests/contract/pro-server.json';

const PROGRAM = fileURLToPath(new URL('../../dist/jellyfesh-pro-server.mjs', import.meta.url));

let github: Server;
let listUrl: string;
beforeAll(async () => {
  github = createServer((_, answer) => answer.end(golden.list));
  await new Promise<void>((resolve) => github.listen(0, '127.0.0.1', resolve));
  listUrl = `http://127.0.0.1:${(github.address() as AddressInfo).port}/pro-codes.json`;
});
afterAll(() => {
  github.close();
});

let data: string;
let running: ChildProcess[];
beforeEach(() => {
  data = mkdtempSync(join(tmpdir(), 'jellyfesh-pro-program-'));
  running = [];
});
afterEach(() => {
  for (const child of running) child.kill('SIGKILL');
  chmodSync(data, 0o700);
  rmSync(data, { recursive: true, force: true });
});

interface Running {
  url: string;
  said: () => string;
  /** How it ended, once it did. */
  ended: Promise<{ code: number | null; signal: string | null }>;
  stop: () => void;
}

/** A free port: what the system gave to somebody else a moment ago. */
async function freePort(): Promise<number> {
  const probe = createServer();
  await new Promise<void>((resolve) => probe.listen(0, '127.0.0.1', resolve));
  const { port } = probe.address() as AddressInfo;
  await new Promise((resolve) => probe.close(resolve));
  return port;
}

/** Starts the program, and waits until it listens or ends. */
async function start(env: Record<string, string> = {}): Promise<Running> {
  const port = await freePort();
  const settings = { LIST_URL: listUrl, LIST_KEYS: golden.public_key, ADMIN_ORIGINS: 'https://owner.github.io', JF_PRO_DATA: data, JF_PRO_PORT: String(port), ...env };
  const child = spawn(process.execPath, ['--disable-warning=ExperimentalWarning', PROGRAM], { env: { PATH: process.env.PATH, ...settings }, stdio: ['ignore', 'pipe', 'pipe'] });
  running.push(child);
  let said = '';
  const ended = new Promise<{ code: number | null; signal: string | null }>((resolve) => child.on('close', (code, signal) => resolve({ code, signal })));
  await new Promise<void>((resolve) => {
    const hear = (part: Buffer) => {
      said += part;
      if (said.includes('The list of codes')) resolve();
    };
    child.stdout.on('data', hear);
    child.stderr.on('data', hear);
    void ended.then(() => resolve());
  });
  return { url: `http://127.0.0.1:${port}`, said: () => said, ended, stop: () => void child.kill('SIGTERM') };
}

const status = async (server: Running) => (await (await fetch(`${server.url}/v1/status`)).json()) as any;
const signIn = async (server: Running, path: string) => JSON.parse(((await (await fetch(`${server.url}/v1/${path}`, { method: 'POST', body: golden.request, headers: { 'x-forwarded-for': '203.0.113.7' } })).json()) as any).payload);

describe('the program', () => {
  it('starts, answers, and knows its devices and its key after a restart', async () => {
    const first = await start({ JF_PRO_BEHIND: 'proxy' });
    const before = await status(first);
    expect(before).toMatchObject({ server: 'jellyfesh-pro', api: 3, list: { version: 9 }, accounts: { sign_up: 'code' } });
    // The golden code's expiry may be past when this runs: either way the server knows the code.
    const { verdict } = await signIn(first, 'activate');
    expect(['active', 'expired']).toContain(verdict);
    first.stop();
    expect(await first.ended).toEqual({ code: 0, signal: null });
    // The database is one whole file once the server has stopped; what it wrote is its own.
    expect(readdirSync(data).sort()).toEqual(['pro.db', 'server-key']);
    for (const name of readdirSync(data)) expect(statSync(join(data, name)).mode & 0o077, name).toBe(0);
    const second = await start({ JF_PRO_BEHIND: 'proxy' });
    expect((await status(second)).keys).toBe(before.keys);
    expect((await signIn(second, 'check')).verdict).toBe(verdict === 'active' ? 'active' : 'expired');
    // It said that it started and where the list is, and nothing about who asked.
    const said = first.said() + second.said();
    expect(said.trim().split('\n')).toHaveLength(4);
    expect(said).toContain(listUrl);
    expect(said).not.toContain('203.0.113.7');
    expect(said).not.toContain(readFileSync(join(data, 'server-key'), 'utf8').trim());
  });

  it('starts without a network, and says that the list is missing', async () => {
    const server = await start({ LIST_URL: 'http://127.0.0.1:9/pro-codes.json' });
    expect((await status(server)).list).toBeNull();
    expect((await fetch(`${server.url}/v1/check`, { method: 'POST', body: golden.request })).status).toBe(503);
    expect(server.said()).toContain('the code list could not be reached');
  });

  it('stops within seconds while a connection is open', async () => {
    const server = await start();
    await (await fetch(server.url, { headers: { connection: 'keep-alive' } })).text();
    const begun = Date.now();
    server.stop();
    expect((await server.ended).code).toBe(0);
    expect(Date.now() - begun).toBeLessThan(8000);
  }, 15_000);

  it('says what keeps it from starting, and ends', async () => {
    const fails = async (env: Record<string, string>) => {
      const server = await start(env);
      expect((await server.ended).code).toBe(1);
      return server.said();
    };
    expect(await fails({ LIST_KEYS: 'ab' })).toMatch(/can't start.*LIST_KEYS must be the public keys/);
    expect(await fails({ JF_PRO_BEHIND: 'funnel' })).toMatch(/JF_PRO_BEHIND must be tailscale, cloudflare or proxy/);
    expect(readdirSync(data)).toEqual([]);
    writeFileSync(join(data, 'server-key'), 'not a key');
    expect(await fails({})).toMatch(/server-key holds no key of this server.*Put the right file back from a copy/);
    expect(readdirSync(data)).toEqual(['server-key']);
    rmSync(join(data, 'server-key'));
    writeFileSync(join(data, 'pro.db'), 'not a database, and long enough to be looked at');
    expect(await fails({})).toMatch(/pro\.db can't be used.*Put it back from a copy/);
  });

  it.skipIf(process.getuid?.() === 0)('says that it can’t write in its folder', async () => {
    chmodSync(data, 0o500);
    const server = await start();
    expect((await server.ended).code).toBe(1);
    expect(server.said()).toMatch(/can't write in its folder/);
  });
});
