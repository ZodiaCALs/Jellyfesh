// Starts the mock servers for the end-to-end tests and for trying the app by hand:
//   Subsonic (CORS on)  http://127.0.0.1:4610   user "demo", password "invented-password"
//   Jellyfin            http://127.0.0.1:4620   the same; Quick Connect codes approve with
//                                               POST /__mock/approve {"Code": "…"}
//   Subsonic (no CORS)  http://127.0.0.1:4630   for the page's CORS diagnosis
//   QQ Music (no CORS)  http://127.0.0.1:4640   WeChat's QR sign-in and the web player's API, as
//                                               the unofficial plugin's mock-service build asks
//                                               them; reached only through a relay (tools/jf-relay)
//   Pro code list       http://127.0.0.1:4650   …/pro-codes/pro-codes.json, as GitHub serves the
//                                               owner's list, signed with the test seed; the test
//                                               build reads it (JF_PRO_CODES_URL, ADR-0032)
//   Website             http://127.0.0.1:4660   website/ as GitHub Pages serves it, for the Pro
//                                               codes controller's tests (/admin/)
//   Subsonic with keys  http://127.0.0.1:4670   OpenSubsonic API keys as Navidrome 0.65 has them:
//                                               "demo"'s key is jf-web-test-key-0001
// Everything they serve is invented: generated sine tones, gradient covers, made-up names.
//
// Usage: node tests/mock/serve.mjs   (ports from MOCK_SUBSONIC_PORT, MOCK_JELLYFIN_PORT, MOCK_NOCORS_PORT,
// MOCK_QQMUSIC_PORT, MOCK_PROCODES_PORT, MOCK_SITE_PORT, MOCK_KEYS_PORT)

import { startJellyfin } from './jellyfin.mjs';
import { startProCodes } from './procodes.mjs';
import { startQqMusic } from './qqmusic.mjs';
import { startSite } from './site.mjs';
import { startSubsonic } from './subsonic.mjs';

const port = (name, fallback) => Number(process.env[name] ?? fallback);

const subsonic = await startSubsonic({ port: port('MOCK_SUBSONIC_PORT', 4610) });
const jellyfin = await startJellyfin({ port: port('MOCK_JELLYFIN_PORT', 4620) });
const nocors = await startSubsonic({ port: port('MOCK_NOCORS_PORT', 4630), cors: false });
const qqmusic = await startQqMusic({ port: port('MOCK_QQMUSIC_PORT', 4640) });
const procodes = await startProCodes({ port: port('MOCK_PROCODES_PORT', 4650) });
const site = await startSite({ port: port('MOCK_SITE_PORT', 4660) });
const keys = await startSubsonic({ port: port('MOCK_KEYS_PORT', 4670), apiKeys: true });

for (const [name, server] of [
  ['Subsonic', subsonic],
  ['Jellyfin', jellyfin],
  ['Subsonic without CORS', nocors],
  ['QQ Music and WeChat, without CORS', qqmusic],
  ['Pro code list', procodes],
  ['Website', site],
  ['Subsonic with API keys', keys],
]) {
  const address = server.address();
  console.log(`mock ${name}: http://127.0.0.1:${address.port}`);
}
