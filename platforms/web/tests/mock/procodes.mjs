// The owner's Pro code list as raw.githubusercontent.com would serve it (ADR-0032), for the
// end-to-end tests and for trying the app by hand: GET …/pro-codes/pro-codes.json. It is signed by
// the controller's own code (website/admin/codes.js) with the TEST SEED [7; 32] as key 3 — never a
// release key: the test build's JF_LICENCE_PUBLIC_KEYS holds its public key (web.yml, docs/web.md).
// It lists TEST_CODE until a test changes it: POST /__mock/pro-codes with
// {"codes": ["…"], "check_at_launch": true, "status": 200, "server": null} (status other than 200: no
// list; a server, PRO_SERVER: the list names it, as the control panel writes one, ADR-0054).
//
// The Pro server's own answers are `proAnswer`'s, for a test that stands in for it: signed with the TEST
// SEED [5; 32] as key 1, whose public key PRO_SERVER names. Never a release key either.

import { createServer } from 'node:http';
import { hashCode, hex, lockOf, normalise, payloadText, payloadTextV2, signList, signListV2, signingKey } from '../../../../website/admin/codes.js';

/** The code the tests enter (invented). */
export const TEST_CODE = 'TESTC-0DE00-00000-JFWEB';
/** The TEST SEED, never a release key. */
const TEST_SEED = '07'.repeat(32);
/** A Pro server the list can name (invented; nothing is there). */
export const PRO_SERVER = {
  url: 'https://jellyfesh-pro.example.workers.dev',
  keys: '1:6e7a1cdd29b0b78fd13af4c5598feff4ef2a97166e3ca6f2e4fbfccd80505bf1',
};

/** `fields` as the Pro server signs what it answers in `context`. */
export async function signed(context, fields) {
  const payload = JSON.stringify(fields);
  const seed = Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), Buffer.alloc(32, 5)]);
  const key = await crypto.subtle.importKey('pkcs8', seed, { name: 'Ed25519' }, false, ['sign']);
  const signature = await crypto.subtle.sign({ name: 'Ed25519' }, key, Buffer.from(`${context}\0${payload}`));
  return JSON.stringify({ format: 1, key_id: 1, payload, signature: hex(new Uint8Array(signature)) });
}

/** What the Pro server answers to `body`: `active`, or `limit` with how many devices the code is on. */
export async function proAnswer(body, { verdict = 'active', devices = 1 } = {}) {
  const asked = JSON.parse(body);
  const now = Date.now();
  return signed('jellyfesh pro server v1', {
    nonce: asked.nonce,
    hash: asked.hash,
    device: asked.device,
    at_ms: now,
    verdict,
    devices,
    limit: 3,
    expires_ms: null,
    check_at_launch: true,
    list_ms: now,
  });
}

export async function startProCodes({ port }) {
  const key = await signingKey(TEST_SEED, 3);
  const state = { codes: [TEST_CODE], check_at_launch: true, status: 200, server: null, version: 1, updated_ms: Date.UTC(2026, 11, 7) };

  async function list() {
    const { version, updated_ms, check_at_launch, server } = state;
    const codes = [];
    for (const code of state.codes.map(normalise)) {
      codes.push({ hash: await hashCode(code), added: '2026-12-07', ...(server && { lock: await lockOf(code), devices: 3 }) });
    }
    if (server) return signListV2(payloadTextV2({ version, updated_ms, check_at_launch, server, codes }), key);
    return signList(payloadText({ version, updated_ms, check_at_launch, codes }), key);
  }

  const server = createServer((req, res) => {
    const headers = { 'access-control-allow-origin': '*', 'cross-origin-resource-policy': 'cross-origin' };
    if (req.method === 'POST' && req.url === '/__mock/pro-codes') {
      let body = '';
      req.on('data', (chunk) => (body += chunk));
      req.on('end', () => {
        const change = JSON.parse(body || '{}');
        if (Array.isArray(change.codes)) state.codes = change.codes;
        if (typeof change.check_at_launch === 'boolean') state.check_at_launch = change.check_at_launch;
        if (typeof change.status === 'number') state.status = change.status;
        if (change.server !== undefined) state.server = change.server;
        state.version += 1;
        state.updated_ms += 60_000;
        res.writeHead(204, headers).end();
      });
      return;
    }
    if (req.method === 'GET' && req.url?.split('?')[0].endsWith('/pro-codes/pro-codes.json')) {
      if (state.status !== 200) {
        res.writeHead(state.status, { ...headers, 'content-type': 'text/plain; charset=utf-8' }).end('404: Not Found');
        return;
      }
      void list().then((text) => res.writeHead(200, { ...headers, 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'max-age=300' }).end(text));
      return;
    }
    res.writeHead(404, headers).end();
  });
  await new Promise((resolve) => server.listen(port, '127.0.0.1', resolve));
  return server;
}
