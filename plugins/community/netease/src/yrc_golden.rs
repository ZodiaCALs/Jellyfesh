//! Golden tests for the YRC conversion (ADR-0022 §6, Tests).
//!
//! Every `tests/golden/yrc/<case>.yrc` is invented test data in NetEase's
//! word-timed format (a first `#` line says what the case is about; the
//! converter skips such lines). Its enhanced LRC is compared with
//! `<case>.elrc`. With a translation (`<case>.trans.lrc`) or a romanisation
//! (`<case>.roma.lrc`) its TTML is compared with `<case>.ttml` too. Both must
//! read back through the core's lyrics parser with every sung line timed
//! word by word, and the translation and the romanisation as tracks.
//!
//! A mismatch fails with both texts. To accept new output, run
//! `UPDATE_GOLDEN=1 cargo test -p jf-community-netease yrc_golden` and
//! review the changed files like any other change.

use std::fs;
use std::path::{Path, PathBuf};

use jf_community_common::lrc;

use crate::{ttml, yrc};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/yrc")
}

fn cases() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yrc"))
        .collect();
    files.sort();
    files
}

/// The core reads `text`: as many sung lines as the YRC has, each timed word
/// by word in order, and `beside` lines in the tracks next to them.
fn check_reads_back(name: &str, text: &str, format: jf_lyrics::Format, sung: usize, beside: usize) {
    let doc = jf_lyrics::parse(text, Some(format))
        .unwrap_or_else(|e| panic!("{name}: the core cannot read it: {e}"));
    assert_eq!(doc.timing, jf_lyrics::Timing::Word, "{name}: word timing");
    let timed: Vec<&jf_lyrics::Line> = doc.lines.iter().filter(|l| !l.words.is_empty()).collect();
    assert_eq!(timed.len(), sung, "{name}: every sung line, word by word");
    for line in timed {
        let mut last = 0;
        for word in &line.words {
            assert!(word.start_ms >= last, "{name}: {:?} goes back in time", word.text);
            assert!(
                word.end_ms >= word.start_ms,
                "{name}: {:?} ends before it starts",
                word.text
            );
            last = word.start_ms;
        }
    }
    let lines: usize = doc.tracks.iter().map(|t| t.lines.len()).sum();
    assert_eq!(
        lines, beside,
        "{name}: lines of the translation and the romanisation"
    );
}

/// Compares `made` with the golden file, or writes it when asked to.
fn compare(golden: &Path, made: &str, failures: &mut Vec<String>) {
    let expected = fs::read_to_string(golden).ok().map(|s| s.replace("\r\n", "\n"));
    if expected.as_deref() == Some(made) {
        return;
    }
    if std::env::var("UPDATE_GOLDEN").is_ok_and(|v| v == "1") {
        fs::write(golden, made).unwrap();
        eprintln!("updated {}", golden.display());
    } else {
        failures.push(format!(
            "{}:\n--- expected\n{}\n--- made\n{made}",
            golden.display(),
            expected.unwrap_or_default()
        ));
    }
}

#[test]
fn golden_files_match() {
    let mut failures = Vec::new();
    let files = cases();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let source = fs::read_to_string(path).unwrap();
        assert!(
            source.starts_with("# Invented test data"),
            "{name}: say that the case is invented"
        );
        let Some(lines) = yrc::parse(&source) else {
            failures.push(format!("{name}: nothing word-timed"));
            continue;
        };
        let sung = lines.iter().filter(|l| l.is_sung()).count();
        let made = yrc::to_elrc(&lines);
        check_reads_back(&name, &made, jf_lyrics::Format::EnhancedLrc, sung, 0);
        compare(&path.with_extension("elrc"), &made, &mut failures);

        let beside = |kind: &str| {
            let text = fs::read_to_string(path.with_extension(kind)).ok()?;
            Some(lrc::parse(&text))
        };
        let (translation, roman) = (beside("trans.lrc"), beside("roma.lrc"));
        if translation.is_none() && roman.is_none() {
            continue;
        }
        let count = [&translation, &roman]
            .into_iter()
            .flatten()
            .map(|extra| yrc::beside(&lines, extra).iter().flatten().count())
            .sum();
        let made = ttml::from_yrc(&lines, translation.as_ref(), roman.as_ref());
        check_reads_back(&name, &made, jf_lyrics::Format::Ttml, sung, count);
        compare(&path.with_extension("ttml"), &made, &mut failures);
    }
    assert!(
        files.len() >= 8,
        "expected the golden cases, found {}",
        files.len()
    );
    assert!(
        failures.is_empty(),
        "{} golden file(s) differ; run with UPDATE_GOLDEN=1 to accept the new output:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn every_golden_file_has_a_case() {
    for entry in fs::read_dir(dir()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if let Some(stem) = [".elrc", ".ttml", ".trans.lrc", ".roma.lrc"]
            .iter()
            .find_map(|end| name.strip_suffix(end))
        {
            assert!(
                path.with_file_name(format!("{stem}.yrc")).exists(),
                "{} has no case",
                path.display()
            );
        }
    }
}
