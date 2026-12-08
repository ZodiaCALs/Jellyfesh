// The owner's Pro code list as raw.githubusercontent.com would serve it (ADR-0032), for the
// end-to-end tests and for trying the app by hand: GET …/pro-codes/pro-codes.json. It is signed by
// the controller's own code (website/admin/codes.js) with the TEST SEED [7; 32] as key 3 — never a
// release key: the test build's JF_LICENCE_PUBLIC_KEYS holds its public key (web.yml, docs/web.md).
// It lists TEST_CODE until a test changes it: POST /__mock/pro-codes with
// {"codes": ["…"], "check_at_launch": true, "status": 200} (status other than 200: no list).

import { createServer } from 'node:http';
import { hashCode, normalise, payloadText, signList, signingKey } from '../../../../website/admin/codes.js';

/** The code the tests enter (invented). */
export const TEST_CODE = 'TESTC-0DE00-00000-JFWEB';
/** The TEST SEED, never a release key. */
const TEST_SEED = '07'.repeat(32);

export async function startProCodes({ port }) {
  const key = await signingKey(TEST_SEED, 3);
  const state = { codes: [TEST_CODE], check_at_launch: true, status: 200, version: 1, updated_ms: Date.UTC(2026, 11, 7) };

  async function list() {
    const codes = [];
    for (const code of state.codes) {
      codes.push({ hash: await hashCode(normalise(code)), added: '2026-12-07' });
    }
    return signList(payloadText({ version: state.version, updated_ms: state.updated_ms, check_at_launch: state.check_at_launch, codes }), key);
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
