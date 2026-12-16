-- The Jellyfesh Pro server's records (ADR-0043 §2): the devices signed in with each code, the
-- history the owner's controller shows, the admin requests' nonces, and the newest list read.
-- Codes are known only by their hash (SHA-256 of "jellyfesh pro code v1\0" and the code); no code
-- and no proof is ever stored. How long each row is kept: src/retention.ts.

-- A device signed in (or signed out) with a code: one row per code and install.
CREATE TABLE devices (
  hash TEXT NOT NULL,                 -- the code's hash, 64 hex digits
  device TEXT NOT NULL,               -- the install's random id, 32 hex digits
  state TEXT NOT NULL CHECK (state IN ('active', 'signed_out')),
  platform TEXT NOT NULL,             -- macos, windows, linux, android or web
  os TEXT NOT NULL,                   -- "macOS 15.2"
  model TEXT NOT NULL,                -- "Mac14,2" (never the name the person gave the device)
  app TEXT NOT NULL,                  -- the Jellyfesh version
  ip TEXT,                            -- the address it last checked from (30 days)
  country TEXT,                       -- Cloudflare's guess from the address: a country code
  city TEXT,                          -- and a city (30 days, like the address)
  first_ms INTEGER NOT NULL,          -- its first sign-in
  last_ms INTEGER NOT NULL,           -- its last sign-in or check
  signed_out_ms INTEGER,              -- when it was signed out
  PRIMARY KEY (hash, device)
);
CREATE INDEX devices_last ON devices (state, last_ms);

-- What happened to a code: sign-ins, refusals, sign-outs, and the owner's changes.
CREATE TABLE events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  hash TEXT NOT NULL,
  at_ms INTEGER NOT NULL,
  kind TEXT NOT NULL,                 -- sign_in, limit, expired, left, sign_out, added, expiry,
                                      -- limit_changed, removed, restored, note
  device TEXT,
  detail TEXT NOT NULL DEFAULT '{}',  -- JSON: the device's platform, os, model and app, or the
                                      -- owner's change (from, to)
  ip TEXT,                            -- for a device's events (30 days)
  country TEXT,
  city TEXT
);
CREATE INDEX events_hash ON events (hash, at_ms);
CREATE INDEX events_at ON events (at_ms);

-- The nonces of admin requests seen in the last 10 minutes: a request is never accepted twice.
CREATE TABLE nonces (
  nonce TEXT PRIMARY KEY,
  at_ms INTEGER NOT NULL
);

-- The server's own state: the newest verified list (key 'list') and since when the controller's
-- switch has been on (key 'switch_on_since_ms').
CREATE TABLE meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
