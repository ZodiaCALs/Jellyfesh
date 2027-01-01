// The website's own files (website/), served as GitHub Pages would, for the controller's tests
// (website/admin, ADR-0032 §4, ADR-0043): http://127.0.0.1:4660/admin/. Its admin/config.json is
// what tools/release/build_site.py writes, for an invented repository, the TEST key (key id 3, seed
// [7; 32], never a release key) and a Pro server at a local address, which the tests answer for with
// page.route; its admin/nas/ are the compose files of server/pro/nas/, as the build copies them.

import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('../../../../website/', import.meta.url));
const NAS = fileURLToPath(new URL('../../../../server/pro/nas/', import.meta.url));
const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json',
  '.yaml': 'text/yaml; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.webp': 'image/webp',
  '.png': 'image/png',
};

/** The controller's settings in the tests. */
export const SITE_CONFIG = {
  repository: 'owner/jellyfesh',
  branch: 'pro-codes',
  path: 'pro-codes.json',
  public_keys: '3:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c',
  // A local address nothing listens on: the tests answer for the Pro server with page.route, and
  // block every request to any other host, so nothing leaves this computer.
  server_url: 'http://127.0.0.1:4661',
};

/** The controller's page, which may also ask the tests' local server: its Content-Security-Policy lets it
 * connect to anything over https, and nothing else. */
function adminPage(source) {
  const allowed = "connect-src 'self' https:";
  if (!source.includes(`${allowed};`)) throw new Error('admin/index.html has no connect-src for the Pro server');
  return source.replace(allowed, `${allowed} ${SITE_CONFIG.server_url}`);
}

export async function startSite({ port }) {
  const server = createServer(async (req, res) => {
    let path = decodeURIComponent((req.url ?? '/').split('?')[0]);
    if (path === '/admin/config.json') {
      res.writeHead(200, { 'content-type': TYPES['.json'] }).end(JSON.stringify(SITE_CONFIG));
      return;
    }
    if (path.endsWith('/')) path += 'index.html';
    const compose = /^\/admin\/nas\/([a-z]+\.yaml)$/.exec(path);
    const file = compose ? join(NAS, compose[1]) : normalize(join(ROOT, path));
    if (!compose && !file.startsWith(ROOT)) {
      res.writeHead(403).end();
      return;
    }
    try {
      let body = await readFile(file);
      if (path === '/admin/index.html') body = adminPage(body.toString('utf8'));
      res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(body);
    } catch {
      res.writeHead(404).end('Not Found');
    }
  });
  await new Promise((resolve) => server.listen(port, '127.0.0.1', resolve));
  return server;
}
