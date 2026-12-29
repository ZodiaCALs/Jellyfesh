// Before the Pro server is deployed (.github/workflows/pro-server.yml): are the two Cloudflare
// secrets right, and does the account have the workers.dev name the server's address needs? The
// owner sets the secrets once and never sees them again, so a wrong one has to be named plainly:
// each problem becomes one error whose title is the thing to fix, which the control panel shows
// (website/admin, the Server page). An account without a workers.dev name gets one, as the
// dashboard does on a first visit. Neither the token nor what Cloudflare says beyond its error
// codes is printed.
//
//   node deploy/account.mjs    CLOUDFLARE_API_TOKEN, CLOUDFLARE_ACCOUNT_ID and OWNER (the GitHub
//                              account, for a new workers.dev name) in the environment; writes
//                              `subdomain` to GITHUB_OUTPUT

import { randomBytes } from 'node:crypto';
import { appendFileSync } from 'node:fs';
import { argv } from 'node:process';
import { pathToFileURL } from 'node:url';

const API = 'https://api.cloudflare.com/client/v4';
/** Cloudflare's error codes, as its own wrangler reads them. */
const NO_SUBDOMAIN = 10007;
const NAME_IS_FREE = 10032;

const TOKEN = 'CLOUDFLARE_API_TOKEN';
const ACCOUNT = 'CLOUDFLARE_ACCOUNT_ID';

/** Something for the owner to put right: `title` names it. */
export class Problem extends Error {
  constructor(title, message) {
    super(message);
    this.title = title;
  }
}

/** What is wrong with the secrets as they were pasted, before Cloudflare is asked. */
function checkSecrets(token, account) {
  const around = (name) => new Problem(name, `The secret ${name} has a space or a line break in it. Copy the value again and replace the secret.`);
  if (/\s/.test(token)) throw around(TOKEN);
  if (/\s/.test(account)) throw around(ACCOUNT);
  if (/^[0-9a-f]{32}$/.test(token)) throw new Problem(TOKEN, `The secret ${TOKEN} looks like an account ID. The API token is the longer text Cloudflare shows once, when the token is made.`);
  if (token.startsWith('cfk_')) throw new Problem(TOKEN, `The secret ${TOKEN} holds the Global API Key, which can do everything on the account. Make an API token with only the two permissions, and replace the secret with it.`);
  if (!/^[\x21-\x7e]+$/.test(token)) throw new Problem(TOKEN, `The secret ${TOKEN} has characters no Cloudflare token has. Copy the token again and replace the secret.`);
  if (!/^[0-9a-f]{32}$/.test(account)) throw new Problem(ACCOUNT, `The secret ${ACCOUNT} is not a Cloudflare account ID, which has 32 characters: digits, and letters from a to f. Copy it from the Cloudflare dashboard, under Workers & Pages, and replace the secret.`);
}

/** One question to Cloudflare's API: `{ok, status, result, codes}`. */
async function ask(fetch, token, path, options = {}) {
  let response;
  try {
    response = await fetch(`${API}${path}`, {
      method: options.method ?? 'GET',
      headers: { authorization: `Bearer ${token}`, ...(options.body ? { 'content-type': 'application/json' } : {}) },
      body: options.body ? JSON.stringify(options.body) : undefined,
    });
  } catch {
    throw new Problem('Cloudflare did not answer', 'Cloudflare could not be reached. Nothing was changed: start the workflow again in a few minutes.');
  }
  const json = await response.json().catch(() => null);
  if (response.status === 429 || response.status >= 500) {
    throw new Problem('Cloudflare did not answer', `Cloudflare answered ${response.status}. Nothing was changed: start the workflow again in a few minutes.`);
  }
  return { ok: response.ok && json?.success === true, status: response.status, result: json?.result ?? null, codes: (json?.errors ?? []).map((e) => e?.code) };
}

/** Whether Cloudflare knows the token at all: an account's own token, or a person's. */
async function isKnown(call, account) {
  for (const path of [`/accounts/${account}/tokens/verify`, '/user/tokens/verify']) {
    const answer = await call(path);
    if (answer.ok && answer.result?.status === 'active') return true;
  }
  return false;
}

/** A workers.dev name for an account that has none: the GitHub account's name, or that with four
 * more characters when it is taken. */
async function makeSubdomain(call, account, owner, random) {
  const base = owner.toLowerCase().replace(/[^a-z0-9-]/g, '').replace(/^-+|-+$/g, '').slice(0, 50) || 'jellyfesh';
  for (const name of [base, `${base}-${random()}`, `${base}-${random()}`]) {
    const free = await call(`/accounts/${account}/workers/subdomains/${name}`);
    if (!free.codes.includes(NAME_IS_FREE)) continue;
    const made = await call(`/accounts/${account}/workers/subdomain`, { method: 'PUT', body: { subdomain: name } });
    if (made.ok && made.result?.subdomain) return made.result.subdomain;
  }
  throw new Problem('No workers.dev name', 'The Cloudflare account has no workers.dev name yet, and it could not be given one. Open Workers & Pages in the Cloudflare dashboard once, which gives it one, then start the workflow again.');
}

/**
 * Checks the secrets with Cloudflare and returns the account's workers.dev name: `{subdomain,
 * made}`. Throws a Problem that says what to put right.
 */
export async function account({ token, account: id, owner, fetch = globalThis.fetch, random = () => randomBytes(2).toString('hex') }) {
  checkSecrets(token, id);
  const call = (path, options) => ask(fetch, token, path, options);
  const workers = await call(`/accounts/${id}/workers/subdomain`);
  const none = workers.codes.includes(NO_SUBDOMAIN);
  const database = await call(`/accounts/${id}/d1/database?name=jellyfesh-pro`);
  const missing = [...(workers.ok || none ? [] : ['Workers Scripts: Edit']), ...(database.ok ? [] : ['D1: Edit'])];
  if (missing.length > 0) {
    if (!(await isKnown(call, id))) {
      throw new Problem(TOKEN, `Cloudflare doesn't accept the token in ${TOKEN}: it was mistyped, was deleted, has expired, or belongs to another account than ${ACCOUNT}. Make a new token and replace the secret.`);
    }
    throw new Problem(
      TOKEN,
      `The token in ${TOKEN} may not use this account: it needs ${missing.join(' and ')}, on the account whose ID is in ${ACCOUNT}. Make a new token with both permissions, or check the account ID, and replace the secret.`,
    );
  }
  if (!none && workers.result?.subdomain) return { subdomain: workers.result.subdomain, made: false };
  return { subdomain: await makeSubdomain(call, id, owner, random), made: true };
}

/** A workflow command's text, with what would end it escaped. */
const escape = (text) => text.replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A');

if (argv[1] && import.meta.url === pathToFileURL(argv[1]).href) {
  const { env } = process;
  try {
    const { subdomain, made } = await account({ token: env[TOKEN] ?? '', account: env[ACCOUNT] ?? '', owner: env.OWNER ?? '' });
    if (made) console.log(`::notice title=workers.dev name made::The account's Workers now have the address ${subdomain}.workers.dev.`);
    else console.log('Cloudflare accepts the token for Workers and D1 on this account.');
    if (env.GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, `subdomain=${subdomain}\n`);
  } catch (error) {
    if (!(error instanceof Problem)) throw error;
    console.log(`::error title=${escape(error.title)}::${escape(error.message)}`);
    process.exitCode = 1;
  }
}
