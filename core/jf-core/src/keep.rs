//! What the core may keep of a source's items, as its content policy says
//! (ADR-0004 `[content_policy]`, ADR-0011, ADR-0037): on disk unless the
//! source keeps nothing (`library_storage = "none"`, as Spotify and the
//! official QQ Music plugin declare), and never longer than its
//! `metadata_ttl`. For You, the sources' kept likes and playlists, and the
//! Discover pages follow it.

use std::collections::HashMap;

use jf_plugin_host::{ContentPolicy, LibraryStorage, PluginHost};

/// One source's rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Keep {
    /// Its items may be written to disk.
    pub disk: bool,
    /// How long its items may be kept, in milliseconds (`None`: no limit).
    pub ttl_ms: Option<i64>,
}

impl Keep {
    /// No limit: the rule of a source the core does not know (its kept items
    /// go when it is uninstalled).
    pub(crate) const ANY: Keep = Keep {
        disk: true,
        ttl_ms: None,
    };

    pub(crate) fn of(policy: &ContentPolicy) -> Keep {
        Keep {
            disk: policy.library_storage != LibraryStorage::None,
            ttl_ms: policy
                .metadata_ttl_secs
                .map(|secs| i64::try_from(secs).unwrap_or(i64::MAX).saturating_mul(1000)),
        }
    }

    /// Whether what was kept at `at_ms` may still be shown at `now_ms`.
    pub(crate) fn fresh(&self, at_ms: i64, now_ms: i64) -> bool {
        self.ttl_ms.is_none_or(|ttl| now_ms.saturating_sub(at_ms) < ttl)
    }
}

/// The rules of the installed sources.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Policies(HashMap<String, Keep>);

impl Policies {
    /// The rules of every plugin `host` has installed.
    pub(crate) fn of_host(host: &PluginHost) -> Policies {
        Policies(
            host.plugins()
                .into_iter()
                .map(|p| (p.id, Keep::of(&p.content_policy)))
                .collect(),
        )
    }

    /// A rule for each plugin named, for tests.
    #[cfg(test)]
    pub(crate) fn from_rules(rules: &[(&str, Keep)]) -> Policies {
        Policies(rules.iter().map(|(id, keep)| ((*id).to_owned(), *keep)).collect())
    }

    /// The source's rule; [`Keep::ANY`] for one not installed.
    pub(crate) fn get(&self, plugin: &str) -> Keep {
        self.0.get(plugin).copied().unwrap_or(Keep::ANY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_policy_decides_disk_and_age() {
        let none = ContentPolicy {
            library_storage: LibraryStorage::None,
            metadata_ttl_secs: Some(3600),
            ..ContentPolicy::default()
        };
        let keep = Keep::of(&none);
        assert_eq!(
            keep,
            Keep {
                disk: false,
                ttl_ms: Some(3_600_000)
            }
        );
        assert!(keep.fresh(1_000, 1_000 + 3_599_999));
        assert!(!keep.fresh(1_000, 1_000 + 3_600_000));
        let full = Keep::of(&ContentPolicy::default());
        assert_eq!(full, Keep::ANY);
        assert!(full.fresh(0, i64::MAX));
        let metadata = ContentPolicy {
            library_storage: LibraryStorage::Metadata,
            ..ContentPolicy::default()
        };
        assert!(Keep::of(&metadata).disk, "metadata may be kept");
        assert_eq!(Policies::default().get("org.example.unknown"), Keep::ANY);
    }
}
