// Makes the server for a NAS (ADR-0058): one file of JavaScript, dist/jellyfesh-pro-server.mjs, that
// needs nothing but Node. The image (Dockerfile) and the release's zip hold this same file. What the
// owner would otherwise have to set is put in, from the variables of the repository that builds it:
//
//   JF_LICENCE_PUBLIC_KEYS  the owner's public keys: they sign the list and the panel's requests
//   JF_PRO_CODES_URL        where the list is; unset, the pro-codes branch of GITHUB_REPOSITORY
//   JF_PRO_ADMIN_ORIGIN     the control panel's site; unset, https://OWNER.github.io
//
// Nothing of it is secret. Without them (a build by hand) the server asks for LIST_KEYS, LIST_URL and
// ADMIN_ORIGINS when it starts.
//
//   node nas/build.mjs

import { mkdirSync, readdirSync, readFileSync } from 'node:fs';
import { env } from 'node:process';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const at = (path) => fileURLToPath(new URL(path, import.meta.url));
const { version } = JSON.parse(readFileSync(at('../package.json'), 'utf8'));
const repository = env.GITHUB_REPOSITORY ?? '';
const owner = repository.split('/')[0].toLowerCase();

const migrations = readdirSync(at('../migrations'))
  .filter((name) => name.endsWith('.sql'))
  .sort()
  .map((name) => ({ name, sql: readFileSync(at(`../migrations/${name}`), 'utf8') }));

mkdirSync(at('../dist/data'), { recursive: true });
await build({
  entryPoints: [at('../src/nas/main.ts')],
  outfile: at('../dist/jellyfesh-pro-server.mjs'),
  bundle: true,
  platform: 'node',
  format: 'esm',
  target: 'node22.16',
  charset: 'utf8',
  banner: { js: `// The Jellyfesh Pro server ${version} for a NAS: node jellyfesh-pro-server.mjs (docs/pro-server.md says the rest).` },
  define: {
    BUILT: JSON.stringify({
      version,
      list_url: env.JF_PRO_CODES_URL || (repository && `https://raw.githubusercontent.com/${repository}/pro-codes/pro-codes.json`),
      list_keys: env.JF_LICENCE_PUBLIC_KEYS ?? '',
      admin_origins: env.JF_PRO_ADMIN_ORIGIN || (owner && `https://${owner}.github.io`),
      migrations,
    }),
  },
});
console.log(`dist/jellyfesh-pro-server.mjs, version ${version}`);
