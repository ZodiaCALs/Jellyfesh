//! The community plugins this build ships (ADR-0029 §5): their ids and
//! versions, read from `plugins/community/*/manifest.toml` when it was
//! built, so the core can say a newer version is in Jellyfesh's Community
//! Plugins when an installed copy is older.

include!(concat!(env!("OUT_DIR"), "/community.rs"));

/// This build's version of community plugin `id`, when it is newer than
/// `installed` (semver); `None` when it is not newer, the build has no such
/// plugin, or a version cannot be read.
pub fn newer(id: &str, installed: &str) -> Option<&'static str> {
    let (_, built) = BUILT.iter().find(|(known, _)| *known == id)?;
    let ours = semver::Version::parse(built).ok()?;
    let theirs = semver::Version::parse(installed).ok()?;
    (ours > theirs).then_some(*built)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builds_community_plugins_are_known_by_version() {
        // The repository's community plugins, as the build read them.
        for id in ["community.unofficial.netease", "community.unofficial.qqmusic"] {
            let (_, version) = BUILT.iter().find(|(known, _)| *known == id).expect(id);
            assert!(semver::Version::parse(version).is_ok(), "{id} {version}");
            assert_eq!(newer(id, version), None, "the same version is not newer");
            assert_eq!(newer(id, "0.0.1"), Some(*version));
            assert_eq!(newer(id, "999.0.0"), None);
            assert_eq!(newer(id, "not a version"), None);
        }
        assert_eq!(newer("org.example.unknown", "0.0.1"), None);
    }
}
