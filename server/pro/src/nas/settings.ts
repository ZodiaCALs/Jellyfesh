// What the server on a NAS is told (ADR-0058 §2): the build has the list's address, the owner's public
// keys and the control panel's address in it, and each can be set by hand in the environment. Only the
// way in has to be said, and the compose files say it.

import { parsePublicKeys } from '../protocol';
import { type Behind, WAYS } from './http';

/** What the build puts into the file (nas/build.mjs). */
export interface Built {
  version: string;
  list_url: string;
  list_keys: string;
  admin_origins: string;
}

export interface Settings {
  listUrl: string;
  listKeys: string;
  adminOrigins: string;
  behind: Behind;
  /** The folder with the database and the key. */
  data: string;
  port: number;
}

/** What `env` says over what was built in, or an error that says what to put right. */
export function settings(env: Record<string, string | undefined>, built: Built): Settings {
  const set = (name: string, otherwise: string) => env[name]?.trim() || otherwise;
  const listUrl = set('LIST_URL', built.list_url);
  const listKeys = set('LIST_KEYS', built.list_keys);
  const adminOrigins = set('ADMIN_ORIGINS', built.admin_origins);
  const behind = (env.JF_PRO_BEHIND ?? '').trim().toLowerCase();
  const port = Number(set('JF_PRO_PORT', '8787'));
  if (!/^https?:\/\/\S+$/.test(listUrl)) throw new Error('LIST_URL must be the address of the signed list of codes');
  if (!parsePublicKeys(listKeys)?.length) throw new Error('LIST_KEYS must be the public keys that sign the list: 1: and 64 hex digits, as in the repository variable JF_LICENCE_PUBLIC_KEYS');
  if (!/^https?:\/\/[^\s/]+(\s*,\s*https?:\/\/[^\s/]+)*$/.test(adminOrigins)) throw new Error('ADMIN_ORIGINS must be the address of the control panel’s site, such as https://name.github.io');
  if (!WAYS.includes(behind as Behind)) throw new Error('JF_PRO_BEHIND must be tailscale, cloudflare or proxy, or not there at all');
  if (!Number.isInteger(port) || port < 1 || port > 65_535) throw new Error('JF_PRO_PORT must be a port from 1 to 65535');
  return { listUrl, listKeys, adminOrigins, behind: behind as Behind, data: set('JF_PRO_DATA', 'data'), port };
}
