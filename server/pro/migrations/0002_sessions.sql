-- What the owner's control panel shows beside the devices and the history (ADR-0054): how much each
-- code is used, day by day, and what a device showed for a code the list has no lock for.

-- The lock of the proof the device showed (as the list would publish it), only while the list has
-- no lock for the code (codes made before v0.1.1): with it the panel can lock the code to the
-- people who really have it. Null for a code with a lock: its proof opened that lock.
ALTER TABLE devices ADD COLUMN lock TEXT;

-- How often each code was used on each day, by system: counts only, nothing about a device.
CREATE TABLE daily (
  hash TEXT NOT NULL,                 -- the code's hash
  day TEXT NOT NULL,                  -- the day in UTC, YYYY-MM-DD
  platform TEXT NOT NULL,             -- macos, windows, linux, android or web
  uses INTEGER NOT NULL,              -- sign-ins and checks that day
  devices INTEGER NOT NULL,           -- the devices they came from, each counted once a day
  PRIMARY KEY (hash, day, platform)
) WITHOUT ROWID;
CREATE INDEX daily_day ON daily (day);
