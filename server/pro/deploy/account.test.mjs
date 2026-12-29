// deploy/account.mjs against an invented Cloudflare: each way the two secrets can be wrong is named,
// an account without a workers.dev name gets one, and the token is never in what is said. Runs in
// Node, as the workflow runs the script (`npm run test:deploy`).

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import test from 'node:test';
import { account, Problem } from './account.mjs';

// Invented: no such token or account exists.
const TOKEN = `cfat_${'INVENTEDinvented0000'.repeat(2)}abcdef`;
const ID = '0123456789abcdef0123456789abcdef';
const WORKERS = `/accounts/${ID}/workers/subdomain`;
const D1 = `/accounts/${ID}/d1/database?name=jellyfesh-pro`;

const good = (result) => ({ status: 200, body: { success: true, errors: [], result } });
const bad = (status, code) => ({ status, body: { success: false, errors: [{ code, message: 'what Cloudflare says' }], result: null } });

/** A Cloudflare that answers `answers` by "METHOD path" (or path), and refuses everything else. */
function cloudflare(answers) {
  const calls = [];
  const fetch = async (url, options) => {
    const path = url.replace('https://api.cloudflare.com/client/v4', '');
    calls.push(`${options.method} ${path}`);
    assert.equal(options.headers.authorization, `Bearer ${TOKEN}`);
    const answer = answers[`${options.method} ${path}`] ?? answers[path] ?? bad(403, 10000);
    if (answer === 'down') throw new TypeError('network down');
    if (answer.body?.result && options.body) answer.sent = JSON.parse(options.body);
    return new Response(JSON.stringify(answer.body), { status: answer.status });
  };
  return { fetch, calls };
}

const run = (answers, options = {}) => account({ token: TOKEN, account: ID, owner: 'Some-Owner', fetch: cloudflare(answers).fetch, random: () => 'ab12', ...options });

/** What a run that fails says. */
async function problem(answers, options) {
  try {
    await run(answers, options);
  } catch (error) {
    assert.ok(error instanceof Problem, String(error));
    assert.ok(!error.message.includes(TOKEN) && !error.message.includes(ID), 'a secret is in the message');
    return error;
  }
  throw new Error('it did not fail');
}

test('an account that is ready says its workers.dev name', async () => {
  assert.deepEqual(await run({ [WORKERS]: good({ subdomain: 'someone' }), [D1]: good([]) }), { subdomain: 'someone', made: false });
});

test('secrets that can’t be right are named before Cloudflare is asked', async () => {
  const { fetch, calls } = cloudflare({});
  const say = async (options) => problem({}, { fetch, ...options });
  assert.equal((await say({ token: `${TOKEN}\n` })).title, 'CLOUDFLARE_API_TOKEN');
  assert.match((await say({ token: `${TOKEN}\n` })).message, /space or a line break/);
  assert.match((await say({ token: ID })).message, /looks like an account ID/);
  assert.match((await say({ token: `cfk_${'a'.repeat(46)}` })).message, /Global API Key/);
  assert.match((await say({ token: 'töken' })).message, /characters no Cloudflare token has/);
  assert.equal((await say({ account: ` ${ID}` })).title, 'CLOUDFLARE_ACCOUNT_ID');
  assert.match((await say({ account: 'someone@example.com' })).message, /32 characters/);
  assert.deepEqual(calls, []);
});

test('a token Cloudflare doesn’t know, and one that lacks a permission', async () => {
  const unknown = await problem({});
  assert.equal(unknown.title, 'CLOUDFLARE_API_TOKEN');
  assert.match(unknown.message, /mistyped, was deleted, has expired/);
  const verify = `/accounts/${ID}/tokens/verify`;
  const active = good({ status: 'active' });
  assert.match((await problem({ [verify]: active })).message, /needs Workers Scripts: Edit and D1: Edit,/);
  assert.match((await problem({ [verify]: active, [WORKERS]: good({ subdomain: 'x' }) })).message, /needs D1: Edit,/);
  assert.match((await problem({ '/user/tokens/verify': active, [D1]: good([]) })).message, /needs Workers Scripts: Edit,/);
  assert.match((await problem({ '/user/tokens/verify': good({ status: 'expired' }), [D1]: good([]) })).message, /has expired/);
});

test('an account without a workers.dev name gets the GitHub account’s, or one near it', async () => {
  const none = { [WORKERS]: bad(404, 10007), [D1]: good([]) };
  const name = (n) => `/accounts/${ID}/workers/subdomains/${n}`;
  const made = good({ subdomain: 'some-owner' });
  assert.deepEqual(await run({ ...none, [name('some-owner')]: bad(404, 10032), [`PUT ${WORKERS}`]: made }), { subdomain: 'some-owner', made: true });
  assert.deepEqual(made.sent, { subdomain: 'some-owner' });
  const other = good({ subdomain: 'some-owner-ab12' });
  const taken = { ...none, [name('some-owner')]: bad(409, 10031), [name('some-owner-ab12')]: bad(404, 10032), [`PUT ${WORKERS}`]: other };
  assert.deepEqual(await run(taken), { subdomain: 'some-owner-ab12', made: true });
  assert.equal((await problem(none)).title, 'No workers.dev name');
});

test('Cloudflare not answering is no one’s mistake', async () => {
  assert.equal((await problem({ [WORKERS]: 'down' })).title, 'Cloudflare did not answer');
  assert.equal((await problem({ [WORKERS]: { status: 503, body: {} } })).title, 'Cloudflare did not answer');
});

test('run by the workflow, it says the problem as one error with its title', () => {
  const env = { ...process.env, CLOUDFLARE_API_TOKEN: 'two words', CLOUDFLARE_ACCOUNT_ID: ID, OWNER: 'x', GITHUB_OUTPUT: '' };
  let out;
  assert.throws(() => execFileSync(process.execPath, [new URL('./account.mjs', import.meta.url).pathname], { env, encoding: 'utf8' }), (error) => {
    out = error.stdout;
    return error.status === 1;
  });
  assert.match(out, /^::error title=CLOUDFLARE_API_TOKEN::The secret CLOUDFLARE_API_TOKEN has a space or a line break in it\./);
});
