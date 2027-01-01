// The server's folder, and who the server is in it (ADR-0058 §2). Nothing of it runs as root: where a
// container starts as root, which the compose files ask for because a NAS's folder can be anyone's,
// the first thing it does is to become the folder's owner.

import { accessSync, chownSync, constants, existsSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

/** The server's own files. */
export const DATABASE = 'pro.db';
export const KEY = 'server-key';
const FILES = [DATABASE, `${DATABASE}-wal`, `${DATABASE}-shm`, KEY, `${KEY}.new`];

/** The user `node` that Node's image has for this, if there is one here. */
function nodeUser(): { uid: number; gid: number } | null {
  const line = existsSync('/etc/passwd') ? /^node:[^:]*:(\d+):(\d+):/m.exec(readFileSync('/etc/passwd', 'utf8')) : null;
  return line ? { uid: Number(line[1]), gid: Number(line[2]) } : null;
}

/** Makes the folder if it isn't there, and stops being root: as the folder's owner, or, when it is
 * root's, as the user `node`, who gets it. */
export function settleIn(folder: string): void {
  mkdirSync(folder, { recursive: true });
  const files = FILES.map((name) => join(folder, name));
  if (process.getuid?.() === 0) {
    const owner = statSync(folder);
    const user = owner.uid === 0 ? nodeUser() : { uid: owner.uid, gid: owner.gid };
    if (user) {
      // Files too: put back from a copy, they can be root's.
      for (const path of [folder, ...files]) {
        if (existsSync(path) && statSync(path).uid !== user.uid) chownSync(path, user.uid, user.gid);
      }
      process.setgroups!([user.gid]);
      process.setgid!(user.gid);
      process.setuid!(user.uid);
    }
  }
  accessSync(folder, constants.R_OK | constants.W_OK | constants.X_OK);
  for (const path of files) if (existsSync(path)) accessSync(path, constants.R_OK | constants.W_OK);
}
