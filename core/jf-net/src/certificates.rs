//! The TLS set-up of every connection.

use std::sync::{Arc, OnceLock};

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// rustls with the `ring` provider, trusting what the operating system trusts: its own
/// certificates and those the person or their company added.
///
/// The system's own check does it on the Mac and on Windows (which fetches a certificate it knows
/// but has not needed yet) and its store on Linux. On Android that check needs a Kotlin component
/// this library cannot bring with it, and without it nothing is trusted, so the certificates are
/// read from the folders Android's own check reads.
pub fn tls() -> TlsConfig {
    static TLS: OnceLock<TlsConfig> = OnceLock::new();
    TLS.get_or_init(|| {
        TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(roots())
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build()
    })
    .clone()
}

#[cfg(not(target_os = "android"))]
fn roots() -> RootCerts {
    RootCerts::PlatformVerifier
}

#[cfg(target_os = "android")]
fn roots() -> RootCerts {
    let roots = android::load(std::path::Path::new("/"), android::user());
    if roots.is_empty() {
        tracing::warn!("no root certificates found; HTTPS will fail");
    }
    RootCerts::new_with_certs(&roots)
}

/// Android's certificate folders, as its `TrustedCertificateStore` reads them.
#[cfg(any(target_os = "android", test))]
mod android {
    use std::collections::HashSet;
    use std::ffi::OsString;
    use std::fs;
    use std::path::Path;

    use rustls::pki_types::CertificateDer;
    use rustls::pki_types::pem::PemObject;
    use ureq::tls::Certificate;

    /// The system's certificates: since Android 14 in the part that updates by itself, before in
    /// the system image. The first folder that exists counts.
    const SYSTEM: [&str; 2] = [
        "apex/com.android.conscrypt/cacerts",
        "system/etc/security/cacerts",
    ];

    /// The Android user the app runs as (a work profile is one of its own): its id is the first
    /// part of the process's.
    #[cfg(target_os = "android")]
    pub(super) fn user() -> u32 {
        use std::os::unix::fs::MetadataExt as _;
        fs::metadata("/proc/self").map_or(0, |own| own.uid() / 100_000)
    }

    /// The certificates under `root` that `user` trusts: the system's without those they turned
    /// off in Android's settings, and those they (or their company) added.
    pub(super) fn load(root: &Path, user: u32) -> Vec<Certificate<'static>> {
        let users = root.join(format!("data/misc/user/{user}"));
        let removed: HashSet<OsString> = names(&users.join("cacerts-removed"));
        let mut found = Vec::new();
        if let Some(system) = SYSTEM.iter().map(|dir| root.join(dir)).find(|dir| dir.is_dir()) {
            read(&system, &removed, &mut found);
        }
        read(&users.join("cacerts-added"), &HashSet::new(), &mut found);
        found
    }

    fn names(dir: &Path) -> HashSet<OsString> {
        fs::read_dir(dir)
            .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default()
    }

    /// Reads every file of `dir` not named in `except`: PEM, with text around it (the system's),
    /// or DER (those added).
    fn read(dir: &Path, except: &HashSet<OsString>, found: &mut Vec<Certificate<'static>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if except.contains(&entry.file_name()) {
                continue;
            }
            let Ok(bytes) = fs::read(entry.path()) else {
                continue;
            };
            let before = found.len();
            found.extend(
                CertificateDer::pem_slice_iter(&bytes)
                    .flatten()
                    .map(|der| Certificate::from_der(&der).to_owned()),
            );
            // DER starts a sequence; rustls leaves out what turns out to be no certificate.
            if found.len() == before && bytes.first() == Some(&0x30) {
                found.push(Certificate::from_der(&bytes).to_owned());
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use std::path::PathBuf;

        use super::*;

        /// Any bytes in PEM armour: what counts here is which files are read.
        fn pem(text: &str) -> String {
            let base64 = match text {
                "one" => "b25l",
                "two" => "dHdv",
                "new" => "bmV3",
                other => panic!("no base64 for {other}"),
            };
            format!(
                "Certificate:\n    Data: text before\n-----BEGIN CERTIFICATE-----\n{base64}\n-----END CERTIFICATE-----\n"
            )
        }

        fn write(root: &Path, path: &str, bytes: impl AsRef<[u8]>) {
            let path: PathBuf = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }

        fn loaded(root: &Path, user: u32) -> Vec<Vec<u8>> {
            let mut all: Vec<Vec<u8>> = load(root, user).iter().map(|c| c.der().to_vec()).collect();
            all.sort();
            all
        }

        #[test]
        fn reads_the_folders_android_reads() {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            assert!(loaded(root, 0).is_empty(), "nothing there is no error");
            write(root, "system/etc/security/cacerts/00000001.0", pem("one"));
            write(root, "system/etc/security/cacerts/00000002.0", pem("two"));
            assert_eq!(loaded(root, 0), [b"one".to_vec(), b"two".to_vec()]);
            // One turned off in Android's settings, and one the person added (DER).
            write(root, "data/misc/user/0/cacerts-removed/00000002.0", b"0two");
            write(root, "data/misc/user/0/cacerts-added/00000003.0", b"0added");
            write(
                root,
                "data/misc/user/0/cacerts-added/readme",
                b"not a certificate",
            );
            assert_eq!(loaded(root, 0), [b"0added".to_vec(), b"one".to_vec()]);
            // Another user's are theirs.
            assert_eq!(loaded(root, 10), [b"one".to_vec(), b"two".to_vec()]);
            // From Android 14 the system's are in the part that updates.
            write(root, "apex/com.android.conscrypt/cacerts/00000004.0", pem("new"));
            assert_eq!(loaded(root, 10), [b"new".to_vec()]);
        }
    }
}
