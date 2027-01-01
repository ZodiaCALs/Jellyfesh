// The Jellyfesh Pro server on a NAS, or any machine of the owner's (ADR-0058): the same code that runs
// on Cloudflare, with what Cloudflare gives a Worker made here: an http server, the database in a file,
// the rate limits, the daily clean-up and the signing key. The build makes one file of it
// (nas/build.mjs), which needs nothing but Node.
//
// It writes only that it started, where the list is and what failed: no addresses, no requests.

import { join } from 'node:path';
import worker, { type Env } from '../index';
import { nextCleanup } from './cleanup';
import { Database, type Migration } from './d1';
import { DATABASE, KEY, settleIn } from './folder';
import { serve } from './http';
import { keyIn } from './key';
import { ADMIN_LIMIT, APP_LIMIT, Limit } from './limits';
import { type Built, settings } from './settings';

/** Put in by the build: what settings.ts has, and the database's migrations. */
declare const BUILT: Built & { migrations: Migration[] };

/** How long requests that are being answered have, once the server should stop. */
const GOODBYE_MS = 5000;

const say = (what: string) => console.log(what);

/** Ends the program with what went wrong, in words the owner can do something with. */
function giveUp(what: string, error: unknown): never {
  console.error(`The server can't start. ${what}: ${error instanceof Error ? error.message : String(error)}.`);
  process.exit(1);
}

function readSettings() {
  try {
    return settings(process.env, BUILT);
  } catch (error) {
    return giveUp('A setting is missing or wrong', error);
  }
}

function openFolder(folder: string): void {
  try {
    settleIn(folder);
  } catch (error) {
    giveUp(`It can't write in its folder ${folder}. Give it a folder it may write in, or give this one to the user it runs as`, error);
  }
}

function openDatabase(path: string): Database {
  try {
    return new Database(path, BUILT.migrations);
  } catch (error) {
    return giveUp(`Its database ${path} can't be used. Put it back from a copy, or move it away to start with an empty one`, error);
  }
}

const { listUrl, listKeys, adminOrigins, behind, data, port } = readSettings();
// What it writes is for its own user only: the database says who has Pro and where they were.
process.umask(0o077);
openFolder(data);
const key = await keyIn(join(data, KEY)).catch((error) => giveUp('Its key', error));
const db = openDatabase(join(data, DATABASE));

const env: Env = {
  DB: db as unknown as D1Database,
  APP_LIMIT: new Limit(APP_LIMIT) as RateLimit,
  ADMIN_LIMIT: new Limit(ADMIN_LIMIT) as RateLimit,
  LIST_URL: listUrl,
  LIST_KEYS: listKeys,
  ADMIN_ORIGINS: adminOrigins,
  SERVER_KEY: key,
};

const server = serve(async (request) => worker.fetch(request as never, env), behind, (what) => console.error(`a request failed: ${what}`));
server.on('error', (error) => giveUp(`It can't listen on port ${port}`, error));
server.listen(port, () => {
  say(`Jellyfesh Pro server ${BUILT.version} on port ${port}, with its data in ${data}`);
  say(`The list of codes: ${listUrl}`);
});

// ---- the daily clean-up -------------------------------------------------------------------------

/** When it was done last. A new server has nothing to clean up yet: its first start counts. */
async function lastCleanup(now: number): Promise<number> {
  await env.DB.prepare("INSERT INTO meta (key, value) VALUES ('cleaned_up_ms', ?1) ON CONFLICT DO NOTHING").bind(String(now)).run();
  return Number((await env.DB.prepare("SELECT value FROM meta WHERE key = 'cleaned_up_ms'").first<{ value: string }>())!.value);
}

async function cleanUp(now: number): Promise<void> {
  const work: Promise<unknown>[] = [];
  await worker.scheduled({ cron: '23 3 * * *', scheduledTime: now, noRetry() {} } as ScheduledController, env, { waitUntil: (promise: Promise<unknown>) => work.push(promise) } as unknown as ExecutionContext);
  await Promise.all(work);
  await env.DB.prepare("UPDATE meta SET value = ?1 WHERE key = 'cleaned_up_ms'").bind(String(now)).run();
  // What a copy of the folder takes is complete.
  db.settle();
}

let due = nextCleanup(Date.now(), await lastCleanup(Date.now()));
// Looked at once a minute, so that a machine that slept, or whose clock was set, is not late for long.
const clock = setInterval(() => {
  const now = Date.now();
  if (now < due) return;
  due = nextCleanup(now, now);
  cleanUp(now).catch((error) => console.error(`the daily clean-up failed: ${error instanceof Error ? error.message : 'unknown'}`));
}, 60_000);

// ---- stopping -----------------------------------------------------------------------------------

function stop(): void {
  clearInterval(clock);
  const end = () => {
    db.close();
    process.exit(0);
  };
  server.close(end);
  server.closeIdleConnections();
  // Connections that a tunnel keeps open, and answers that take too long.
  setTimeout(() => server.closeAllConnections(), GOODBYE_MS).unref();
}
for (const signal of ['SIGTERM', 'SIGINT'] as const) process.once(signal, stop);
