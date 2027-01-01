// The key that signs the server's answers (ADR-0058 §1), in a file beside the database: made at the
// first start, readable by the server only, and never printed. On Cloudflare it is a secret of the
// Worker, in the same form: `1:` and 64 hex digits.

import { randomBytes } from 'node:crypto';
import { closeSync, existsSync, fsyncSync, openSync, readFileSync, renameSync, writeSync } from 'node:fs';
import { signingKey } from '../protocol';

/** The key in the file at `path`, made now if there is none yet. */
export async function keyIn(path: string): Promise<string> {
  if (!existsSync(path)) {
    // Written beside it first: a start that is cut short leaves no half a key.
    const written = `${path}.new`;
    const file = openSync(written, 'w', 0o600);
    writeSync(file, `1:${randomBytes(32).toString('hex')}\n`);
    fsyncSync(file);
    closeSync(file);
    renameSync(written, path);
  }
  const key = readFileSync(path, 'utf8').trim();
  if (!(await signingKey(key).catch(() => null))) {
    throw new Error(`${path} holds no key of this server (a number, a colon and 64 hex digits). Put the right file back from a copy. Without one, delete it: the server makes a new key, and every device has to sign in again`);
  }
  return key;
}
