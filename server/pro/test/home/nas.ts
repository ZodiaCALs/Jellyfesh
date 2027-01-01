// The server as it is on a NAS (src/nas), for the same tests: its database in a file of its own, its
// limits, and its http server behind a Cloudflare Tunnel, which says who the visitor is and where.
// The tests' requests go to it over the loopback. This module also stands for `cloudflare:workers`,
// whose `env` the tests look into.

import { mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { request as ask } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll } from 'vitest';
import worker, { type Env } from '../../src/index';
import { Database } from '../../src/nas/d1';
import { serve } from '../../src/nas/http';
import { ADMIN_LIMIT, APP_LIMIT, Limit } from '../../src/nas/limits';
import { TEST_VARS } from '../vars';

const folder = new URL('../../migrations/', import.meta.url);
export const MIGRATIONS = readdirSync(folder)
  .sort()
  .map((name) => ({ name, sql: readFileSync(new URL(name, folder), 'utf8') }));

const data = mkdtempSync(join(tmpdir(), 'jellyfesh-pro-'));
const db = new Database(join(data, 'pro.db'), MIGRATIONS);

export const env = {
  DB: db as unknown as D1Database,
  APP_LIMIT: new Limit(APP_LIMIT) as RateLimit,
  ADMIN_LIMIT: new Limit(ADMIN_LIMIT) as RateLimit,
  ...TEST_VARS,
} satisfies Env;

/** What the http side said went wrong: nothing should. */
const failures: string[] = [];
const server = serve(async (request) => worker.fetch(request as never, env), 'cloudflare', (what) => failures.push(what));
await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
const { port } = server.address() as AddressInfo;

afterAll(() => {
  server.close();
  server.closeAllConnections();
  db.close();
  rmSync(data, { recursive: true, force: true });
  if (failures.length > 0) throw new Error(`requests failed: ${failures.join('; ')}`);
});

export async function call(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  const body = Buffer.from(await request.arrayBuffer());
  return new Promise((resolve, reject) => {
    const sent = ask({ host: '127.0.0.1', port, path: pathname, method: request.method, headers: Object.fromEntries(request.headers) }, (answer) => {
      const parts: Buffer[] = [];
      answer.on('data', (part) => parts.push(part)).on('end', () => {
        const status = answer.statusCode!;
        const headers = Object.entries(answer.headers).map(([name, value]) => [name, String(value)] as [string, string]);
        resolve(new Response(status === 204 ? null : Buffer.concat(parts), { status, headers }));
      });
    });
    sent.on('error', reject);
    sent.end(body);
  });
}
