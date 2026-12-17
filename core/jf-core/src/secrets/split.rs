//! Secrets longer than one keystore entry holds, for Windows' Credential
//! Manager (ADR-0027, amendment 1).
//!
//! Credential Manager keeps a password as UTF-16 and refuses a blob over
//! `CRED_MAX_CREDENTIAL_BLOB_SIZE`, 2,560 bytes, which is 1,280 UTF-16 code
//! units (`windows-native-keyring-store` 1.1 answers `TooLong`). A 2048-bit
//! RSA private key in PEM is about 1,700 characters, and the host lets a
//! plugin keep up to 64 KiB in one secret. [`Split`] keeps a value that fits
//! in one entry exactly as before, and a longer one in a head entry and parts:
//!
//! * **The head**, under the secret's own key, starts with [`MARKER`], then
//!   `<slot> <parts> <length> <hash>` and a newline, then the value's first
//!   characters. `slot` is `a` or `b`, `parts` how many entries follow (two
//!   digits), `length` the value's length in UTF-8 bytes and `hash` the first
//!   32 hex digits of its BLAKE3 hash.
//! * **The parts** are `<key>~a1`, `<key>~a2`, … (or `~b1`, …): the rest of
//!   the value in order, each within the limit. Plugin secret names cannot
//!   hold `~` and the host's own names only start with one, so no other key
//!   looks like a part. Part names come from the key, never from what an
//!   entry says, so a value cannot point a read anywhere else.
//! * **Writes** go to the slot the head does not name, then the head (one
//!   entry, which Credential Manager replaces whole) switches to them, then
//!   the old slot's parts are deleted, last first. A write that fails or
//!   stops halfway leaves the old value whole. The parts it left behind are
//!   always a run from `1`, which the next write to that slot, or a delete,
//!   removes.
//! * **Reads** check the length and the hash. A value read while another
//!   process (the `jf` CLI, say) was replacing it is read again once; one
//!   still broken counts as none (logged, never the value), so signing in
//!   again replaces it. A part the keystore refuses to read is an error, as a
//!   refused head is.
//! * **Deletes** remove the head, its parts and anything left in either slot.
//! * **Entries from before**, one per secret, read as they are; a value that
//!   fits stays one entry, so earlier versions (and the `jf` CLI of v0.1.0)
//!   still read it. A split value reads as its head there: it could not be
//!   stored at all before.
//!
//! Every call holds one lock, so the threads of one process never interleave
//! two writes of a key.

use std::fmt;
use std::sync::Mutex;

use jf_plugin_host::{SecretError, SecretStore};

use super::lock;

/// Credential Manager's limit in UTF-16 code units: its 2,560-byte blob over
/// two bytes a unit.
pub(crate) const CREDENTIAL_MANAGER_UNITS: usize = 2560 / 2;

/// What a head entry starts with. No secret a plugin keeps starts with NUL
/// in practice; one that does is stored split, so it still reads back as it
/// was.
pub(crate) const MARKER: &str = "\u{0}jellyfesh-parts:1 ";

/// Most parts after the head: the host's largest secret (64 KiB) takes at
/// most 51 at Credential Manager's limit.
const MAX_PARTS: usize = 64;

/// Hex digits of the hash a head keeps.
const HASH_DIGITS: usize = 32;

/// The two slots a value's parts take turns in.
const SLOTS: [char; 2] = ['a', 'b'];

/// A parsed head.
struct Head {
    slot: char,
    parts: usize,
    len: usize,
    hash: String,
    first: String,
}

/// What a key's entry holds now.
enum Stored {
    Absent,
    /// One entry: from before, or a value that fits.
    Whole,
    Split(Head),
    /// It starts like a head but cannot be read as one.
    Damaged,
}

/// Why a split value could not be put together.
enum Broken {
    /// A part is missing or the value does not match its head: read again,
    /// then count it as none.
    Torn(String),
    /// The keystore refused to read a part.
    Failed(SecretError),
}

/// Secrets of any length over `raw`, whose entries hold at most `limit`
/// UTF-16 code units each (see the module docs).
pub(crate) struct Split<S> {
    raw: S,
    limit: usize,
    gate: Mutex<()>,
}

impl<S: SecretStore> Split<S> {
    /// Over a store with one entry per key that refuses longer values.
    pub(crate) fn new(raw: S, limit: usize) -> Split<S> {
        Split {
            raw,
            limit,
            gate: Mutex::new(()),
        }
    }

    /// What `key`'s entry holds.
    fn stored(&self, key: &str) -> Result<Stored, SecretError> {
        Ok(match self.raw.get(key)? {
            None => Stored::Absent,
            Some(text) => match text.strip_prefix(MARKER) {
                None => Stored::Whole,
                Some(rest) => parse(rest).map_or(Stored::Damaged, Stored::Split),
            },
        })
    }

    /// The value of a head, with its parts.
    fn assemble(&self, key: &str, head: Head) -> Result<String, Broken> {
        let mut value = head.first;
        for index in 1..=head.parts {
            match self.raw.get(&part_key(key, head.slot, index)) {
                Ok(Some(part)) => value.push_str(&part),
                Ok(None) => return Err(Broken::Torn(format!("part {index} of {} is missing", head.parts))),
                Err(e) => return Err(Broken::Failed(e)),
            }
        }
        if value.len() != head.len || hash(&value) != head.hash {
            return Err(Broken::Torn("its parts do not match its head".into()));
        }
        Ok(value)
    }

    /// Deletes parts `count` down to `1` of `slot`, then anything left after
    /// them (best effort: a part left behind is removed by the next delete).
    fn remove_slot(&self, key: &str, slot: char, count: usize) {
        for index in (1..=count).rev() {
            if let Err(error) = self.raw.delete(&part_key(key, slot, index)) {
                tracing::warn!(%error, "could not delete part of a long secret; the next sign-out removes it");
            }
        }
        self.sweep(key, slot, count + 1);
    }

    /// Deletes the run of parts of `slot` from `from` on that an interrupted
    /// write or delete left behind, last first.
    fn sweep(&self, key: &str, slot: char, from: usize) {
        let mut found = Vec::new();
        for index in from..=MAX_PARTS {
            match self.raw.get(&part_key(key, slot, index)) {
                Ok(Some(_)) => found.push(index),
                Ok(None) | Err(_) => break,
            }
        }
        for index in found.into_iter().rev() {
            if let Err(error) = self.raw.delete(&part_key(key, slot, index)) {
                tracing::warn!(%error, "could not delete a part left behind by a long secret");
            }
        }
    }

    fn get_locked(&self, key: &str) -> Result<Option<String>, SecretError> {
        let mut torn = String::new();
        // Once more after a torn read: another process may have been writing.
        for _ in 0..2 {
            let Some(text) = self.raw.get(key)? else {
                return Ok(None);
            };
            let Some(rest) = text.strip_prefix(MARKER) else {
                return Ok(Some(text));
            };
            let Some(head) = parse(rest) else {
                torn = "its head cannot be read".into();
                break;
            };
            match self.assemble(key, head) {
                Ok(value) => return Ok(Some(value)),
                Err(Broken::Failed(e)) => return Err(e),
                Err(Broken::Torn(why)) => torn = why,
            }
        }
        tracing::warn!("a long secret is damaged ({torn}); it counts as none until it is stored again");
        Ok(None)
    }

    fn set_locked(&self, key: &str, value: &str) -> Result<(), SecretError> {
        // An entry that cannot be read (another program's, in another form)
        // is replaced, as one entry per secret always was; parts it may have
        // left are swept.
        let before = self.stored(key).unwrap_or(Stored::Damaged);
        if units(value) <= self.limit && !value.starts_with(MARKER) {
            self.raw.set(key, value)?;
            match before {
                Stored::Split(old) => self.remove_slot(key, old.slot, old.parts),
                Stored::Damaged => SLOTS.iter().for_each(|slot| self.sweep(key, *slot, 1)),
                Stored::Absent | Stored::Whole => {}
            }
            return Ok(());
        }
        let slot = match &before {
            Stored::Split(old) => other(old.slot),
            _ => SLOTS[0],
        };
        let digest = hash(value);
        let room = self
            .limit
            .checked_sub(units(&header(slot, MAX_PARTS, value.len(), &digest)))
            .filter(|room| *room > 0)
            .ok_or_else(|| {
                SecretError("the keystore's entries are too small to hold a secret in parts".into())
            })?;
        let (first, mut rest) = split_units(value, room);
        let mut parts = Vec::new();
        while !rest.is_empty() {
            let (part, tail) = split_units(rest, self.limit);
            parts.push(part);
            rest = tail;
        }
        if parts.len() > MAX_PARTS {
            return Err(SecretError(format!(
                "this secret is too long for the system's keystore ({} characters, at most about {} fit)",
                value.chars().count(),
                room + MAX_PARTS * self.limit
            )));
        }
        for (at, part) in parts.iter().enumerate() {
            if let Err(e) = self.raw.set(&part_key(key, slot, at + 1), part) {
                self.remove_slot(key, slot, at);
                return Err(e);
            }
        }
        self.sweep(key, slot, parts.len() + 1);
        let head = format!("{}{first}", header(slot, parts.len(), value.len(), &digest));
        if let Err(e) = self.raw.set(key, &head) {
            self.remove_slot(key, slot, parts.len());
            return Err(e);
        }
        match before {
            Stored::Split(old) => self.remove_slot(key, old.slot, old.parts),
            Stored::Damaged => self.sweep(key, other(slot), 1),
            Stored::Absent | Stored::Whole => {}
        }
        Ok(())
    }

    fn delete_locked(&self, key: &str) -> Result<(), SecretError> {
        let before = self.stored(key);
        self.raw.delete(key)?;
        if let Ok(Stored::Split(old)) = before {
            self.remove_slot(key, old.slot, old.parts);
        }
        for slot in SLOTS {
            self.sweep(key, slot, 1);
        }
        Ok(())
    }
}

impl<S: SecretStore> SecretStore for Split<S> {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        let _held = lock(&self.gate);
        self.get_locked(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        let _held = lock(&self.gate);
        self.set_locked(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        let _held = lock(&self.gate);
        self.delete_locked(key)
    }
}

impl<S: fmt::Debug> fmt::Debug for Split<S> {
    /// Never a secret.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Split")
            .field("raw", &self.raw)
            .field("limit", &self.limit)
            .finish_non_exhaustive()
    }
}

/// The key of part `index` (from 1) of `slot`.
fn part_key(key: &str, slot: char, index: usize) -> String {
    format!("{key}~{slot}{index}")
}

fn other(slot: char) -> char {
    if slot == SLOTS[0] { SLOTS[1] } else { SLOTS[0] }
}

/// A value's length in UTF-16 code units, as Credential Manager counts it.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The first 32 hex digits of `text`'s BLAKE3 hash.
fn hash(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex()[..HASH_DIGITS].to_owned()
}

/// A head's first line: the marker, the slot, the number of parts (two
/// digits, so its length does not depend on it), the length and the hash.
fn header(slot: char, parts: usize, len: usize, digest: &str) -> String {
    format!("{MARKER}{slot} {parts:02} {len} {digest}\n")
}

/// A head's text after the marker, or `None` when it is not one.
fn parse(rest: &str) -> Option<Head> {
    let (line, first) = rest.split_once('\n')?;
    let mut fields = line.split(' ');
    let slot = match fields.next()? {
        "a" => 'a',
        "b" => 'b',
        _ => return None,
    };
    let parts: usize = fields.next()?.parse().ok().filter(|n| *n <= MAX_PARTS)?;
    let len: usize = fields.next()?.parse().ok()?;
    let hash = fields
        .next()
        .filter(|h| h.len() == HASH_DIGITS && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    if fields.next().is_some() {
        return None;
    }
    Some(Head {
        slot,
        parts,
        len,
        hash: hash.to_owned(),
        first: first.to_owned(),
    })
}

/// `text` split after at most `max` UTF-16 code units, never inside a
/// character (a surrogate pair stays whole).
fn split_units(text: &str, max: usize) -> (&str, &str) {
    let mut count = 0;
    for (at, c) in text.char_indices() {
        count += c.len_utf16();
        if count > max {
            return text.split_at(at);
        }
    }
    (text, "")
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    use super::*;
    use crate::secrets::{Check, PROBE_KEY, Selection};

    const KEY: &str = "jellyfesh/org.jellyfesh.netease/a1/private-key";
    const OTHER: &str = "jellyfesh/org.jellyfesh.netease/a1/session";

    /// What `windows-native-keyring-store` 1.1 answers for a password over
    /// the limit (`keyring_core::Error::TooLong`'s text).
    const TOO_LONG: &str =
        "Value of 'password encoded as UTF-16' is longer than the platform limit of 2560 chars";

    /// Credential Manager as `keyring` gives it to the core, in memory: one
    /// entry per key, and a password whose UTF-16 encoding is over 2,560
    /// bytes is refused. It logs every call (keys only) and can fail writes,
    /// reads of some keys, or run a step between two reads.
    #[derive(Clone, Default)]
    struct Manager(Arc<Mutex<ManagerState>>);

    /// What another process does between two reads (see `after_read`).
    type Meanwhile = Box<dyn FnOnce(&mut BTreeMap<String, String>) + Send>;

    #[derive(Default)]
    struct ManagerState {
        entries: BTreeMap<String, String>,
        calls: Vec<String>,
        /// Writes succeed this many more times, then fail.
        writes_left: Option<usize>,
        /// Reads of these keys fail.
        unreadable: BTreeSet<String>,
        /// Runs once, after the next read of this key (another process).
        after_read: Option<(String, Meanwhile)>,
    }

    impl fmt::Debug for Manager {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("Manager")
        }
    }

    impl Manager {
        fn with(entries: &[(&str, &str)]) -> Manager {
            let manager = Manager::default();
            lock(&manager.0).entries = entries
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            manager
        }
        fn keys(&self) -> Vec<String> {
            lock(&self.0).entries.keys().cloned().collect()
        }
        fn entry(&self, key: &str) -> Option<String> {
            lock(&self.0).entries.get(key).cloned()
        }
        fn put(&self, key: &str, value: &str) {
            lock(&self.0).entries.insert(key.into(), value.into());
        }
        fn calls(&self) -> Vec<String> {
            lock(&self.0).calls.clone()
        }
    }

    impl SecretStore for Manager {
        fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
            let mut state = lock(&self.0);
            state.calls.push(format!("get {key}"));
            if state.unreadable.contains(key) {
                return Err(SecretError(
                    "Couldn't access platform storage: access denied".into(),
                ));
            }
            let value = state.entries.get(key).cloned();
            if state.after_read.as_ref().is_some_and(|(k, _)| k == key) {
                let (_, step) = state.after_read.take().unwrap();
                step(&mut state.entries);
            }
            Ok(value)
        }
        fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
            let mut state = lock(&self.0);
            state.calls.push(format!("set {key}"));
            if value.encode_utf16().count() * 2 > 2560 {
                return Err(SecretError(TOO_LONG.into()));
            }
            // A new value replaces one that could not be read.
            state.unreadable.remove(key);
            if let Some(left) = &mut state.writes_left {
                if *left == 0 {
                    return Err(SecretError("Platform failure: Windows error code 1312".into()));
                }
                *left -= 1;
            }
            state.entries.insert(key.into(), value.into());
            Ok(())
        }
        fn delete(&self, key: &str) -> Result<(), SecretError> {
            let mut state = lock(&self.0);
            state.calls.push(format!("delete {key}"));
            state.entries.remove(key);
            Ok(())
        }
    }

    fn store(manager: &Manager) -> Split<Manager> {
        Split::new(manager.clone(), CREDENTIAL_MANAGER_UNITS)
    }

    /// A 2048-bit RSA private key's PEM as the official NetEase plugin
    /// stores it: 1,704 characters (invented text, not a key).
    fn pem() -> String {
        let body: String = (0..1624)
            .map(|i| {
                char::from(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"[i * 7 % 64])
            })
            .collect();
        let lines: Vec<&str> = body
            .as_bytes()
            .chunks(64)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect();
        format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----",
            lines.join("\n")
        )
    }

    #[test]
    fn credential_manager_refuses_a_private_key_in_one_entry() {
        let manager = Manager::default();
        let key = pem();
        assert!(key.len() > 1700 && key.len() < 1710, "{}", key.len());
        // The bug: one entry per secret cannot hold it.
        assert_eq!(manager.set(KEY, &key).unwrap_err().0, TOO_LONG);
        // The limit is 2,560 bytes of UTF-16: 1,280 units, whatever the script.
        assert!(manager.set(KEY, &"a".repeat(1280)).is_ok());
        assert!(manager.set(KEY, &"a".repeat(1281)).is_err());
        assert!(manager.set(KEY, &"網".repeat(1280)).is_ok());
        assert!(manager.set(KEY, &"🎵".repeat(640)).is_ok());
        assert!(manager.set(KEY, &"🎵".repeat(641)).is_err());
    }

    #[test]
    fn a_value_that_fits_stays_one_entry_as_before() {
        let manager = Manager::with(&[(OTHER, r#"{"access_token":"saved by v0.1.0"}"#)]);
        let store = store(&manager);
        // An entry from before reads as it is.
        assert_eq!(
            store.get(OTHER).unwrap().as_deref(),
            Some(r#"{"access_token":"saved by v0.1.0"}"#)
        );
        for value in ["t", &"x".repeat(1280), &"網".repeat(1280), &"🎵".repeat(640)] {
            store.set(KEY, value).unwrap();
            assert_eq!(manager.entry(KEY).as_deref(), Some(value), "stored as it is");
            assert_eq!(store.get(KEY).unwrap().as_deref(), Some(value));
        }
        assert_eq!(manager.keys(), [KEY, OTHER], "one entry each");
    }

    #[test]
    fn the_pro_code_stays_one_entry_that_earlier_versions_read() {
        // The Jellyfesh Pro code (ADR-0032, ADR-0043) is 20 characters under the host's own
        // name: a code kept by v0.1.0 reads as it is, and one kept now is one entry v0.1.0 reads.
        let code_secret = crate::pro::CODE_SECRET;
        let manager = Manager::with(&[(code_secret, "ABCDE0FGHJ1KMNPQRSTV")]);
        let store = store(&manager);
        assert_eq!(
            store.get(code_secret).unwrap().as_deref(),
            Some("ABCDE0FGHJ1KMNPQRSTV")
        );
        store.set(code_secret, "TESTC0DE00000000JFWB").unwrap();
        assert_eq!(
            manager.entry(code_secret).as_deref(),
            Some("TESTC0DE00000000JFWB"),
            "one entry, as before"
        );
        assert_eq!(manager.keys(), [code_secret]);
        store.delete(code_secret).unwrap();
        assert!(manager.keys().is_empty());
    }

    #[test]
    fn a_long_value_is_kept_in_parts_and_read_back() {
        let manager = Manager::default();
        let store = store(&manager);
        let key = pem();
        store.set(KEY, &key).unwrap();
        assert_eq!(store.get(KEY).unwrap().as_deref(), Some(key.as_str()));
        assert_eq!(manager.keys(), [KEY.to_string(), format!("{KEY}~a1")]);
        let head = manager.entry(KEY).unwrap();
        assert!(head.starts_with(MARKER), "{head:?}");
        assert!(!head.contains("END PRIVATE KEY"), "the rest is in the part");
        // The host's largest secret (64 KiB), and every entry within the limit
        // (the manager refuses anything longer).
        let largest: String = (0..64 * 1024)
            .map(|i| char::from(b'a' + (i % 26) as u8))
            .collect();
        store.set(OTHER, &largest).unwrap();
        assert_eq!(store.get(OTHER).unwrap().as_deref(), Some(largest.as_str()));
        let parts = manager
            .keys()
            .iter()
            .filter(|k| k.starts_with(&format!("{OTHER}~")))
            .count();
        assert_eq!(parts, 51);
        assert_eq!(
            store.get(KEY).unwrap().as_deref(),
            Some(key.as_str()),
            "untouched"
        );
    }

    #[test]
    fn characters_are_never_cut_in_half() {
        let manager = Manager::default();
        let store = store(&manager);
        for value in [
            // An emoji where the head ends, then where the first part ends.
            format!("{}🎵{}", "a".repeat(1217), "b".repeat(2000)),
            format!("{}{}🎵{}", "a".repeat(1218), "b".repeat(1279), "c".repeat(100)),
            "🎵網a".repeat(1500),
            format!("{}🎵", "é".repeat(2559)),
        ] {
            store.set(KEY, &value).unwrap();
            assert_eq!(store.get(KEY).unwrap().as_deref(), Some(value.as_str()));
        }
    }

    #[test]
    fn writes_take_turns_in_two_slots_and_remove_the_old_parts() {
        let manager = Manager::default();
        let store = store(&manager);
        let long = |c: char| c.to_string().repeat(3000);
        store.set(KEY, &long('a')).unwrap();
        assert_eq!(
            manager.keys(),
            [KEY.to_string(), format!("{KEY}~a1"), format!("{KEY}~a2")]
        );
        store.set(KEY, &long('b')).unwrap();
        assert_eq!(
            manager.keys(),
            [KEY.to_string(), format!("{KEY}~b1"), format!("{KEY}~b2")]
        );
        assert_eq!(store.get(KEY).unwrap(), Some(long('b')));
        store.set(KEY, &long('c')).unwrap();
        assert_eq!(
            manager.keys(),
            [KEY.to_string(), format!("{KEY}~a1"), format!("{KEY}~a2")]
        );
        // A short value goes back to one entry, its parts gone.
        store.set(KEY, "short").unwrap();
        assert_eq!(manager.keys(), [KEY]);
        assert_eq!(manager.entry(KEY).as_deref(), Some("short"));
    }

    #[test]
    fn a_delete_removes_every_part_and_what_was_left_behind() {
        let manager = Manager::default();
        let store = store(&manager);
        store.set(KEY, &"x".repeat(4000)).unwrap();
        // Parts an interrupted write left in the other slot.
        manager.put(&format!("{KEY}~b1"), "left");
        manager.put(&format!("{KEY}~b2"), "behind");
        store.set(OTHER, "kept").unwrap();
        store.delete(KEY).unwrap();
        assert_eq!(manager.keys(), [OTHER]);
        assert_eq!(store.get(KEY).unwrap(), None);
        // Deleting what is not there is not an error, and a whole entry goes too.
        store.delete(KEY).unwrap();
        store.delete(OTHER).unwrap();
        assert!(manager.keys().is_empty());
    }

    #[test]
    fn a_failed_write_leaves_the_old_value_whole() {
        let manager = Manager::default();
        let store = store(&manager);
        let old = "o".repeat(3000);
        store.set(KEY, &old).unwrap();
        let before = manager.keys();
        // The second part of the new value fails (a keystore error).
        lock(&manager.0).writes_left = Some(1);
        let error = store.set(KEY, &"n".repeat(3000)).unwrap_err();
        assert!(error.0.contains("1312"), "{error}");
        lock(&manager.0).writes_left = None;
        assert_eq!(store.get(KEY).unwrap(), Some(old.clone()));
        assert_eq!(manager.keys(), before, "nothing of the new value is left");
        // The head itself fails: the same.
        lock(&manager.0).writes_left = Some(2);
        assert!(store.set(KEY, &"n".repeat(3000)).is_err());
        lock(&manager.0).writes_left = None;
        assert_eq!(store.get(KEY).unwrap(), Some(old));
        assert_eq!(manager.keys(), before);
    }

    #[test]
    fn parts_a_crash_left_behind_are_replaced_and_swept() {
        let manager = Manager::default();
        let store = store(&manager);
        let old = "o".repeat(3000);
        store.set(KEY, &old).unwrap();
        // A write of three parts to slot b stopped before its head: the old value reads.
        for index in 1..=3 {
            manager.put(&format!("{KEY}~b{index}"), "half-written");
        }
        assert_eq!(store.get(KEY).unwrap(), Some(old));
        // The next write goes to slot b, replaces its first part and sweeps
        // the other two.
        let new = "n".repeat(2400);
        store.set(KEY, &new).unwrap();
        assert_eq!(manager.keys(), [KEY.to_string(), format!("{KEY}~b1")]);
        assert_eq!(store.get(KEY).unwrap(), Some(new));
    }

    #[test]
    fn a_value_replaced_by_another_process_while_read_is_read_again() {
        let manager = Manager::default();
        let app = store(&manager);
        let old = "o".repeat(3000);
        app.set(KEY, &old).unwrap();
        // What the jf CLI leaves when it replaces that value: parts in slot b,
        // the head switched to them, slot a deleted.
        let new = "n".repeat(3000);
        let replaced = Manager::default();
        let cli = store(&replaced);
        cli.set(KEY, &old).unwrap();
        cli.set(KEY, &new).unwrap();
        let after = lock(&replaced.0).entries.clone();
        assert!(after.contains_key(&format!("{KEY}~b1")) && !after.contains_key(&format!("{KEY}~a1")));
        // It does so just after the app has read the old head.
        lock(&manager.0).after_read = Some((KEY.to_string(), Box::new(move |entries| *entries = after)));
        assert_eq!(app.get(KEY).unwrap(), Some(new), "read again");
        assert!(lock(&manager.0).after_read.is_none(), "the CLI's write happened");
    }

    #[test]
    fn a_damaged_value_counts_as_none_and_is_replaced() {
        let manager = Manager::default();
        let store = store(&manager);
        store.set(KEY, &"x".repeat(3000)).unwrap();
        // Its second part is gone.
        lock(&manager.0).entries.remove(&format!("{KEY}~a2"));
        assert_eq!(store.get(KEY).unwrap(), None);
        // A part that does not match the head.
        store.set(KEY, &"y".repeat(3000)).unwrap();
        manager.put(&format!("{KEY}~b1"), &"z".repeat(1280));
        assert_eq!(store.get(KEY).unwrap(), None);
        // A head that cannot be read.
        manager.put(KEY, &format!("{MARKER}q 01 3000 nothex\nabc"));
        assert_eq!(store.get(KEY).unwrap(), None);
        // Storing again replaces it and sweeps both slots.
        store.set(KEY, "fresh").unwrap();
        assert_eq!(manager.keys(), [KEY]);
        assert_eq!(store.get(KEY).unwrap().as_deref(), Some("fresh"));
    }

    #[test]
    fn a_part_the_keystore_will_not_read_is_an_error() {
        let manager = Manager::default();
        let store = store(&manager);
        store.set(KEY, &"x".repeat(3000)).unwrap();
        lock(&manager.0).unreadable.insert(format!("{KEY}~a1"));
        let error = store.get(KEY).unwrap_err();
        assert!(error.0.contains("access denied"), "{error}");
    }

    #[test]
    fn an_entry_that_cannot_be_read_is_replaced() {
        // Another program's credential under the same name, in a form
        // keyring cannot read as a password.
        let manager = Manager::with(&[(KEY, "not ours")]);
        lock(&manager.0).unreadable.insert(KEY.to_string());
        let store = store(&manager);
        assert!(store.get(KEY).is_err());
        store.set(KEY, &pem()).unwrap();
        assert_eq!(store.get(KEY).unwrap(), Some(pem()));
        assert_eq!(manager.keys(), [KEY.to_string(), format!("{KEY}~a1")]);
    }

    #[test]
    fn the_app_and_the_cli_share_the_entries() {
        let manager = Manager::default();
        let (app, cli) = (store(&manager), store(&manager));
        let key = pem();
        app.set(KEY, &key).unwrap();
        assert_eq!(cli.get(KEY).unwrap().as_deref(), Some(key.as_str()));
        cli.set(KEY, "replaced by the CLI").unwrap();
        assert_eq!(app.get(KEY).unwrap().as_deref(), Some("replaced by the CLI"));
        cli.set(KEY, &key).unwrap();
        app.delete(KEY).unwrap();
        assert_eq!(cli.get(KEY).unwrap(), None);
        assert!(manager.keys().is_empty());
    }

    #[test]
    fn a_value_that_starts_like_a_head_reads_back_as_it_was() {
        let manager = Manager::default();
        let store = store(&manager);
        for value in [format!("{MARKER}a 01 3 0123\nxyz"), MARKER.to_string()] {
            store.set(KEY, &value).unwrap();
            assert_eq!(store.get(KEY).unwrap(), Some(value));
        }
    }

    #[test]
    fn a_value_too_long_even_in_parts_is_refused_in_words() {
        let manager = Manager::default();
        let store = store(&manager);
        let error = store.set(KEY, &"x".repeat(100_000)).unwrap_err();
        assert!(error.0.contains("too long for the system's keystore"), "{error}");
        assert!(manager.keys().is_empty(), "nothing is written");
    }

    #[test]
    fn the_keystore_check_and_long_secrets_through_the_selection() {
        let manager = Manager::default();
        let selection = Selection::new(Some(Arc::new(store(&manager))));
        assert_eq!(selection.run_check(), Check::Keystore);
        assert_eq!(manager.calls(), [format!("get {PROBE_KEY}")]);
        let key = pem();
        selection.set(KEY, &key).unwrap();
        assert_eq!(selection.get(KEY).unwrap().as_deref(), Some(key.as_str()));
        selection.delete(KEY).unwrap();
        assert!(manager.keys().is_empty());
    }

    #[test]
    fn its_debug_text_shows_no_secret() {
        let manager = Manager::default();
        let store = store(&manager);
        store.set(KEY, "hunter2").unwrap();
        let shown = format!("{store:?}");
        assert!(!shown.contains("hunter2"), "{shown}");
    }
}
