//! Embeds the id and version of each community plugin this build ships
//! (`plugins/community/*/manifest.toml`), so the core can tell an installed
//! copy that is older (ADR-0029 §5). Only the top-level `id` and `version`
//! lines are read; no dependency is needed for that.

use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/community");
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let manifest = entry.path().join("manifest.toml");
            let Ok(text) = std::fs::read_to_string(&manifest) else {
                continue;
            };
            println!("cargo::rerun-if-changed={}", manifest.display());
            if let (Some(id), Some(version)) = (top_level(&text, "id"), top_level(&text, "version")) {
                found.push((id, version));
            }
        }
    }
    found.sort();
    let mut out = String::from(
        "/// Each community plugin in this build: (id, version).\npub const BUILT: &[(&str, &str)] = &[\n",
    );
    for (id, version) in &found {
        out += &format!("    ({id:?}, {version:?}),\n");
    }
    out += "];\n";
    let path = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("community.rs");
    std::fs::write(path, out).expect("writing community.rs");
}

/// The string value of a top-level `key = "value"` line (before the first
/// table).
fn top_level(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            break;
        }
        let Some(rest) = line.strip_prefix(key) else {
            continue;
        };
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let value = value.trim().strip_prefix('"')?;
        return value.split('"').next().map(str::to_owned);
    }
    None
}
