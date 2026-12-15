//! Jellyfesh Pro codes (ADR-0032 §1).
//!
//! A code is 20 Crockford base32 characters (100 random bits), shown as
//! `XXXXX-XXXXX-XXXXX-XXXXX`. Reading one ignores case, white space,
//! hyphens and their look-alikes, zero-width characters and the soft
//! hyphen; reads full-width letters and digits as ASCII; and takes `O` for
//! `0` and `I` or `L` for `1`. Only [`Code::hash`] is ever published: the
//! code itself stays on the device.
//!
//! Since ADR-0043 the apps also send the Pro server the code's
//! [`Code::proof`], a second hash in its own domain, and the list publishes
//! the proof's [`CodeProof::lock`], a hash of the proof. The server checks a
//! proof against the lock, so the hashes anyone can read in the public list
//! are not enough to sign devices in with a code (and fill its device
//! limit); the proof itself is never published and the server never keeps
//! it.

use sha2::{Digest, Sha256};

use crate::ALPHABET;

/// Characters in a code.
pub const CODE_LEN: usize = 20;
/// Characters in each group of the displayed code.
pub const GROUP_LEN: usize = 5;
/// The domain of a code's hash: `SHA-256(HASH_CONTEXT ‖ the 20 characters)`.
pub const HASH_CONTEXT: &[u8] = b"jellyfesh pro code v1\0";
/// The domain of a code's proof: `SHA-256(PROOF_CONTEXT ‖ the 20 characters)`.
pub const PROOF_CONTEXT: &[u8] = b"jellyfesh pro code proof v1\0";
/// The domain of a proof's lock: `SHA-256(LOCK_CONTEXT ‖ the proof's 32 bytes)`.
pub const LOCK_CONTEXT: &[u8] = b"jellyfesh pro code lock v1\0";

/// A code as it is kept: 20 characters of Crockford base32, upper case.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Code([u8; CODE_LEN]);

/// Never prints the code: only its last group, as the apps show it.
impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Code(…-{})", self.suffix())
    }
}

impl Code {
    /// The code in `text`, or `None` when it is not one.
    pub fn parse(text: &str) -> Option<Code> {
        let mut out = [0u8; CODE_LEN];
        let mut n = 0;
        for c in text.chars().map(fold_width) {
            if c.is_whitespace() || is_dash(c) || is_invisible(c) {
                continue;
            }
            let digit = digit(c)?;
            if n == CODE_LEN {
                return None;
            }
            out[n] = ALPHABET[digit];
            n += 1;
        }
        (n == CODE_LEN).then_some(Code(out))
    }

    /// The 20 characters.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// `XXXXX-XXXXX-XXXXX-XXXXX`.
    pub fn display(&self) -> String {
        self.0
            .chunks(GROUP_LEN)
            .map(|group| std::str::from_utf8(group).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("-")
    }

    /// The last group, shown as "code …-ABCDE".
    pub fn suffix(&self) -> &str {
        &self.as_str()[CODE_LEN - GROUP_LEN..]
    }

    /// What the list holds for this code.
    pub fn hash(&self) -> CodeHash {
        CodeHash(digest(HASH_CONTEXT, &self.0))
    }

    /// What the apps send the Pro server to show they hold this code
    /// (ADR-0043): never published, and never kept by the server.
    pub fn proof(&self) -> CodeProof {
        CodeProof(digest(PROOF_CONTEXT, &self.0))
    }

    /// A new random code (tools and tests; the controller makes its own).
    #[cfg(feature = "issue")]
    pub fn generate() -> Code {
        let mut bytes = [0u8; CODE_LEN];
        getrandom::fill(&mut bytes).expect("the operating system's random numbers");
        Code::from_symbols(&bytes)
    }

    /// The code whose characters are `symbols`' low five bits (256 is a
    /// multiple of 32, so uniform bytes give uniform characters).
    #[cfg(feature = "issue")]
    pub fn from_symbols(symbols: &[u8; CODE_LEN]) -> Code {
        Code(symbols.map(|b| ALPHABET[usize::from(b & 31)]))
    }
}

/// A code's hash: 32 bytes, written as 64 lower-case hex digits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CodeHash(pub [u8; 32]);

impl std::fmt::Debug for CodeHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CodeHash({})", self.to_hex())
    }
}

impl CodeHash {
    pub fn to_hex(&self) -> String {
        crate::hex(&self.0)
    }

    /// 64 hex digits (either case), or `None`.
    pub fn from_hex(text: &str) -> Option<CodeHash> {
        crate::unhex::<32>(text).map(CodeHash)
    }
}

/// A code's proof (ADR-0043): 32 bytes, written as 64 lower-case hex digits.
/// It lets whoever has it sign devices in with the code, so it is kept like
/// the code's other state and never printed.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CodeProof(pub [u8; 32]);

impl std::fmt::Debug for CodeProof {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CodeProof(…)")
    }
}

impl CodeProof {
    pub fn to_hex(&self) -> String {
        crate::hex(&self.0)
    }

    /// 64 hex digits (either case), or `None`.
    pub fn from_hex(text: &str) -> Option<CodeProof> {
        crate::unhex::<32>(text).map(CodeProof)
    }

    /// What the list publishes for this proof, for the server to check it.
    pub fn lock(&self) -> CodeLock {
        CodeLock(digest(LOCK_CONTEXT, &self.0))
    }
}

/// A proof's lock, as the list holds it: 32 bytes, 64 lower-case hex digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CodeLock(pub [u8; 32]);

impl std::fmt::Debug for CodeLock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CodeLock({})", self.to_hex())
    }
}

impl CodeLock {
    pub fn to_hex(&self) -> String {
        crate::hex(&self.0)
    }

    /// 64 hex digits (either case), or `None`.
    pub fn from_hex(text: &str) -> Option<CodeLock> {
        crate::unhex::<32>(text).map(CodeLock)
    }
}

/// `SHA-256(context ‖ bytes)`.
fn digest(context: &[u8], bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(context);
    hasher.update(bytes);
    hasher.finalize().into()
}

/// Full-width ASCII (U+FF01–U+FF5E) as ASCII, and the ideographic space as
/// a space; anything else as it is.
fn fold_width(c: char) -> char {
    match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        '\u{3000}' => ' ',
        _ => c,
    }
}

/// Hyphens and the marks a keyboard or an input method types for one.
fn is_dash(c: char) -> bool {
    matches!(
        c,
        '-' | '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{fe58}' | '\u{fe63}' | '\u{30fc}' | '\u{ff70}'
    )
}

/// Characters copying and pasting can carry without showing them.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{00ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}')
}

/// A Crockford digit's value, with its look-alikes.
fn digit(c: char) -> Option<usize> {
    if !c.is_ascii() {
        return None;
    }
    let c = match c.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        c => c,
    };
    ALPHABET.iter().position(|&a| a == c as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";

    #[test]
    fn reads_codes_however_they_are_typed() {
        let code = Code::parse(CODE).unwrap();
        assert_eq!(code.as_str(), "7K3QF9XH2MR4TWZ0CBND");
        assert_eq!(code.display(), CODE);
        assert_eq!(code.suffix(), "0CBND");
        for typed in [
            "7k3qf9xh2mr4twz0cbnd",
            " 7K3QF 9XH2M\tR4TWZ\n0CBND ",
            "7K3QF–9XH2M—R4TWZ−0CBND",
            "７Ｋ３ＱＦ－９ＸＨ２Ｍ－Ｒ４ＴＷＺ－０ＣＢＮＤ",
            "7K3QFー9XH2MーR4TWZー0CBND",
            "7K3QF\u{200b}9XH2M\u{00ad}R4TWZ\u{feff}0CBND",
            "7K3QF\u{3000}9XH2M\u{3000}R4TWZ\u{3000}OCBND",
        ] {
            assert_eq!(Code::parse(typed), Some(code.clone()), "{typed:?}");
        }
        // O reads as 0, and I and L as 1.
        assert_eq!(
            Code::parse("IIIII-LLLLL-OOOOO-iloio").unwrap().as_str(),
            "11111111110000011010"
        );
    }

    #[test]
    fn refuses_what_is_not_a_code() {
        for text in [
            "",
            "7K3QF-9XH2M-R4TWZ-0CBN",
            "7K3QF-9XH2M-R4TWZ-0CBNDA",
            "7K3QF-9XH2M-R4TWZ-0CBNU",
            "7K3QF_9XH2M_R4TWZ_0CBND",
            "7K3QF.9XH2M.R4TWZ.0CBND",
            "7K3QF-9XH2M-R4TWZ-0CBNé",
            // A licence key is far longer.
            "JFP1-041G206H-K15G8DBZ-DZ551Q00-027GMPAK-R7TM0PRH-2GFH5QRA-K26A0QNG",
        ] {
            assert_eq!(Code::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_hash_is_domain_separated_and_hex() {
        let code = Code::parse(CODE).unwrap();
        let hash = code.hash();
        let mut plain = Sha256::new();
        plain.update(code.as_str());
        assert_ne!(hash.0, <[u8; 32]>::from(plain.finalize()), "not the bare SHA-256");
        let hex = hash.to_hex();
        assert_eq!(hex.len(), 64);
        assert!(
            hex.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_eq!(CodeHash::from_hex(&hex), Some(hash));
        assert_eq!(CodeHash::from_hex(&hex.to_uppercase()), Some(hash));
        assert_eq!(CodeHash::from_hex(&hex[1..]), None);
        assert!(!format!("{code:?}").contains("7K3QF"), "Debug hides the code");
    }

    #[test]
    fn the_proof_and_its_lock_are_their_own_domains() {
        let code = Code::parse(CODE).unwrap();
        let (hash, proof) = (code.hash(), code.proof());
        assert_ne!(hash.0, proof.0, "the proof is not the published hash");
        let lock = proof.lock();
        assert_ne!(lock.0, hash.0);
        assert_ne!(lock.0, proof.0);
        // The lock is the hash of the proof's bytes, not of the code.
        assert_eq!(lock.0, digest(LOCK_CONTEXT, &proof.0));
        assert_ne!(lock.0, digest(LOCK_CONTEXT, code.as_str().as_bytes()));
        assert_eq!(CodeProof::from_hex(&proof.to_hex()), Some(proof));
        assert_eq!(CodeLock::from_hex(&lock.to_hex()), Some(lock));
        assert_eq!(format!("{proof:?}"), "CodeProof(…)", "Debug hides the proof");
        // No context is a prefix of another.
        for (a, b) in [
            (HASH_CONTEXT, PROOF_CONTEXT),
            (HASH_CONTEXT, LOCK_CONTEXT),
            (PROOF_CONTEXT, LOCK_CONTEXT),
        ] {
            assert!(!a.starts_with(b) && !b.starts_with(a));
        }
    }
}
