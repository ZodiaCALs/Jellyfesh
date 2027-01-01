-- Accounts (ADR-0057): a name and a password as a second way to hold Pro. In devices, events and
-- daily an account stands under its id where a code stands under its hash, and devices.lock holds
-- the lock of the secret the device made when it signed in to the account. No password is ever
-- stored, nor the key an app makes from it: only the verifier, which signs nobody in.

CREATE TABLE accounts (
  id TEXT PRIMARY KEY,                -- 32 random bytes, 64 hex digits
  name TEXT NOT NULL,                 -- the name the person chose, in NFKC
  folded TEXT NOT NULL UNIQUE,        -- and in lower case: two names are the same when theirs are
  verifier TEXT NOT NULL,             -- SHA-256 over the id and the password's key
  made_by TEXT NOT NULL CHECK (made_by IN ('owner', 'person')),
  pro INTEGER NOT NULL DEFAULT 0,     -- 1: the owner gave it Pro
  pro_until_ms INTEGER,               -- until when (null: for good)
  devices INTEGER,                    -- its device limit (null: none)
  code TEXT UNIQUE,                   -- the hash of the code joined to it: one account at most
  temporary INTEGER NOT NULL DEFAULT 0, -- 1: the owner made its password, the person should choose one
  blocked INTEGER NOT NULL DEFAULT 0, -- 1: the owner blocked its sign-in
  note TEXT,                          -- the owner's, sealed with their key: this server can't read it
  made_ms INTEGER NOT NULL,
  last_ms INTEGER                     -- its first use on the last day it was used, or a later sign-in
                                      -- (its devices know each check)
);

-- What is counted against guessing and filling, for a day: wrong passwords, and accounts made.
CREATE TABLE tries (
  id INTEGER PRIMARY KEY,
  at_ms INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('password', 'account')),
  name TEXT NOT NULL,                 -- a hash of the name tried (people type passwords there too)
  address TEXT NOT NULL               -- the address it came from; of an IPv6 one its network
);
CREATE INDEX tries_address ON tries (address, kind, at_ms);
CREATE INDEX tries_name ON tries (name, at_ms);
