//! `jf-text-model`: makes and checks the text model AI Sorting downloads
//! (ADR-0030 §5). CI runs it (`.github/workflows/text-model.yml`); nobody
//! makes the file by hand.
//!
//! ```sh
//! jf-text-model convert --pin tools/jf-text-model/models/granite-107m-multilingual.toml \
//!     --input published --revision <commit> --out dist/model.safetensors
//! jf-text-model check dist/model.safetensors
//! jf-text-model sha256 dist/model.safetensors
//! jf-text-model embed dist/model.safetensors "a text" "another text"
//! ```
//!
//! `convert` checks the published files against the pin file's SHA-256 sums,
//! converts them (byte for byte the same on every run) and checks the result's
//! SHA-256 and size. It exits with 0 when everything matched, with 3 when the
//! pin file is not filled in yet (it prints the values to commit, and CI then
//! attaches nothing), and with 1 on any error or mismatch.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use sha2::{Digest, Sha256};

/// The exit status of a conversion whose pin file is not filled in yet.
const NOT_PINNED: u8 = 3;

#[derive(Parser)]
#[command(
    name = "jf-text-model",
    version,
    about = "Makes and checks AI Sorting's text model"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Converts the published files into our model file and checks every checksum.
    Convert {
        /// The pin file (tools/jf-text-model/models/<id>.toml).
        #[arg(long)]
        pin: PathBuf,
        /// The folder the published files were downloaded into, as in the repository.
        #[arg(long)]
        input: PathBuf,
        /// The repository commit the files come from (required while the pin has none).
        #[arg(long)]
        revision: Option<String>,
        /// Where to write the model file.
        #[arg(long)]
        out: PathBuf,
    },
    /// Loads a model file and checks that it understands a few sentences.
    Check { model: PathBuf },
    /// Prints a file's SHA-256.
    Sha256 { file: PathBuf },
    /// Prints the vectors of some texts as JSON.
    Embed { model: PathBuf, texts: Vec<String> },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Convert {
            pin,
            input,
            revision,
            out,
        } => convert(&pin, &input, revision.as_deref(), &out),
        Command::Check { model } => check(&model).map(|()| ExitCode::SUCCESS),
        Command::Sha256 { file } => sha256(&file).map(|(hex, _)| {
            println!("{hex}");
            ExitCode::SUCCESS
        }),
        Command::Embed { model, texts } => embed(&model, &texts).map(|()| ExitCode::SUCCESS),
    };
    result.unwrap_or_else(|e| {
        eprintln!("jf-text-model: {e:#}");
        ExitCode::FAILURE
    })
}

/// A pin file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pin {
    repository: String,
    revision: String,
    files: Vec<String>,
    output: String,
    max_tokens: usize,
    inputs: BTreeMap<String, String>,
    result: Option<(String, u64)>,
}

impl Pin {
    fn parse(text: &str) -> Result<Pin> {
        let table: toml::Table = toml::from_str(text).context("the pin file is not TOML")?;
        let string = |key: &str| -> Result<String> {
            table
                .get(key)
                .and_then(toml::Value::as_str)
                .map(str::to_owned)
                .with_context(|| format!("the pin file has no {key}"))
        };
        let revision = string("revision")?;
        ensure!(
            revision.is_empty() || is_hex(&revision, 40),
            "the pin's revision must be a 40-character commit"
        );
        let files = table
            .get("files")
            .and_then(toml::Value::as_array)
            .context("the pin file has no files")?
            .iter()
            .map(|f| f.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .context("the pin's files must be strings")?;
        ensure!(
            files
                .iter()
                .all(|f| !f.is_empty() && !f.contains("..") && !f.starts_with('/')),
            "the pin's files must be paths inside the repository"
        );
        let inputs = match table.get("inputs") {
            None => BTreeMap::new(),
            Some(value) => value
                .as_table()
                .context("[inputs] must be a table")?
                .iter()
                .map(|(k, v)| match v.as_str() {
                    Some(hex) if is_hex(hex, 64) => Ok((k.clone(), hex.to_ascii_lowercase())),
                    _ => bail!("[inputs] {k} must be a SHA-256 in hex"),
                })
                .collect::<Result<_>>()?,
        };
        let result = match table.get("result").and_then(toml::Value::as_table) {
            Some(r) if r.is_empty() => None,
            None => None,
            Some(r) => {
                let hex = r.get("sha256").and_then(toml::Value::as_str).unwrap_or_default();
                let bytes = r.get("bytes").and_then(toml::Value::as_integer).unwrap_or(0);
                ensure!(is_hex(hex, 64) && bytes > 0, "[result] needs sha256 and bytes");
                Some((hex.to_ascii_lowercase(), bytes as u64))
            }
        };
        let max_tokens = table
            .get("max_tokens")
            .and_then(toml::Value::as_integer)
            .and_then(|n| usize::try_from(n).ok())
            .context("the pin file has no max_tokens")?;
        Ok(Pin {
            repository: string("repository")?,
            revision,
            files,
            output: string("output")?,
            max_tokens,
            inputs,
            result,
        })
    }
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn convert(pin_path: &Path, input: &Path, revision: Option<&str>, out: &Path) -> Result<ExitCode> {
    let pin = Pin::parse(
        &std::fs::read_to_string(pin_path).with_context(|| format!("reading {}", pin_path.display()))?,
    )?;
    let revision = match (pin.revision.as_str(), revision) {
        ("", Some(given)) => {
            ensure!(is_hex(given, 40), "--revision must be a 40-character commit");
            given.to_ascii_lowercase()
        }
        ("", None) => bail!("the pin has no revision yet: pass the one the files were downloaded at"),
        (pinned, Some(given)) if !pinned.eq_ignore_ascii_case(given) => {
            bail!("the files are from {given}, but the pin says {pinned}")
        }
        (pinned, _) => pinned.to_ascii_lowercase(),
    };
    let mut complete = !pin.revision.is_empty();
    let mut inputs = BTreeMap::new();
    for file in &pin.files {
        let (hex, _) = sha256(&input.join(file))?;
        match pin.inputs.get(file) {
            Some(expected) if *expected != hex => {
                bail!("{file} has SHA-256 {hex}, but the pin says {expected}")
            }
            Some(_) => {}
            None => complete = false,
        }
        inputs.insert(file.clone(), hex);
    }
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let options = jf_text::Conversion {
        source: format!("{}@{revision}", pin.repository),
        max_tokens: pin.max_tokens,
    };
    let config = jf_text::convert(input, out, &options).context("converting")?;
    let (hex, bytes) = sha256(out)?;
    println!(
        "{}: {} layers, {} dimensions, {} pieces, {} tokens at most; {bytes} bytes, SHA-256 {hex}",
        pin.output, config.layers, config.hidden, config.vocab, config.max_tokens
    );
    match &pin.result {
        Some((expected, size)) if *expected != hex || *size != bytes => {
            bail!(
                "the result is {bytes} bytes with SHA-256 {hex}, but the pin says {size} bytes with {expected}"
            )
        }
        Some(_) => {}
        None => complete = false,
    }
    if complete {
        println!("every checksum matches the pin");
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "\nThe pin is not filled in yet. Commit these values in {}:\n",
        pin_path.display()
    );
    println!("revision = \"{revision}\"\n\n[inputs]");
    for (file, hex) in &inputs {
        println!("\"{file}\" = \"{hex}\"");
    }
    println!("\n[result]\nsha256 = \"{hex}\"\nbytes = {bytes}");
    Ok(ExitCode::from(NOT_PINNED))
}

/// A file's SHA-256 in lowercase hex, and its size.
fn sha256(path: &Path) -> Result<(String, u64)> {
    let mut file = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut size = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .with_context(|| format!("reading {}", path.display()))?;
        if n == 0 {
            break;
        }
        size += n as u64;
        hasher.update(&buf[..n]);
    }
    let hex = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((hex, size))
}

/// Sentences the model must place sensibly: each line's first two say the
/// same in different languages, the third is about something else.
const CHECKS: [[&str; 3]; 5] = [
    [
        "I love you so much",
        "我非常爱你",
        "The train leaves at seven tomorrow morning",
    ],
    [
        "The rain keeps falling and I feel so alone",
        "雨が降り続いて、私はとても寂しい",
        "Add two cups of flour and bake for twenty minutes",
    ],
    [
        "Let's dance together all night long",
        "今晚我们一起跳舞到天亮",
        "The invoice is due at the end of the month",
    ],
    [
        "Good morning, how are you today?",
        "안녕하세요, 오늘 잘 지내세요?",
        "Photosynthesis turns light into chemical energy",
    ],
    [
        "我想念我们一起度过的那个夏天",
        "I miss the summer we spent together",
        "Tighten the bolts before you mount the wheel",
    ],
];

/// The least a paraphrase must beat an unrelated sentence by.
const MARGIN: f32 = 0.05;

fn check(path: &Path) -> Result<()> {
    let model = jf_text::TextModel::open(path).context("opening the model")?;
    let cancel = AtomicBool::new(false);
    let mut failed = 0;
    for [a, b, other] in CHECKS {
        let v = model.embed(&[a, b, other], None, &cancel)?;
        let same = dot(&v[0], &v[1]);
        let different = dot(&v[0], &v[2]);
        let ok = same > different + MARGIN;
        failed += usize::from(!ok);
        println!(
            "{} {same:.3} vs {different:.3}: {a:?} ~ {b:?}, not {other:?}",
            if ok { "ok  " } else { "FAIL" }
        );
    }
    ensure!(failed == 0, "{failed} of {} checks failed", CHECKS.len());
    Ok(())
}

fn embed(path: &Path, texts: &[String]) -> Result<()> {
    let model = jf_text::TextModel::open(path).context("opening the model")?;
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let vectors = model.embed(&refs, None, &AtomicBool::new(false))?;
    for (text, v) in texts.iter().zip(&vectors) {
        let numbers: Vec<String> = v.iter().map(|x| format!("{x:.6}")).collect();
        println!(
            "{{\"text\":{text:?},\"tokens\":{},\"vector\":[{}]}}",
            model.tokenize(text).len(),
            numbers.join(",")
        );
    }
    Ok(())
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY: &str = include_str!("../models/granite-107m-multilingual.toml");

    #[test]
    fn the_committed_pin_parses() {
        let pin = Pin::parse(EMPTY).unwrap();
        assert_eq!(pin.repository, "ibm-granite/granite-embedding-107m-multilingual");
        assert_eq!(pin.max_tokens, 256);
        assert!(pin.files.contains(&"model.safetensors".to_owned()));
        assert!(pin.revision.is_empty() || is_hex(&pin.revision, 40));
    }

    #[test]
    fn a_filled_in_pin_parses_and_bad_ones_do_not() {
        let rev = "0123456789abcdef0123456789abcdef01234567";
        let sum = "a".repeat(64);
        let full = format!(
            "repository = \"r\"\nrevision = \"{rev}\"\nfiles = [\"model.safetensors\"]\noutput = \"o\"\nmax_tokens = 256\n\
             [inputs]\n\"model.safetensors\" = \"{sum}\"\n[result]\nsha256 = \"{sum}\"\nbytes = 10\n"
        );
        let pin = Pin::parse(&full).unwrap();
        assert_eq!(pin.revision, rev);
        assert_eq!(pin.inputs["model.safetensors"], sum);
        assert_eq!(pin.result, Some((sum.clone(), 10)));
        for (bad, why) in [
            (full.replace(rev, "main"), "revision"),
            (
                full.replace(
                    "\"model.safetensors\" =",
                    "\"model.safetensors\" = \"x\"\n\"other\" =",
                ),
                "SHA-256",
            ),
            (full.replace("bytes = 10", ""), "[result]"),
            (
                full.replace("[\"model.safetensors\"]", "[\"../etc/passwd\"]"),
                "inside",
            ),
        ] {
            let err = Pin::parse(&bad).unwrap_err().to_string();
            assert!(err.contains(why), "{why:?} not in {err:?}");
        }
    }

    #[test]
    fn hashes_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, b"abc").unwrap();
        let (hex, size) = sha256(&path).unwrap();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(size, 3);
    }

    #[test]
    fn convert_needs_a_revision_and_the_files() {
        let dir = tempfile::tempdir().unwrap();
        let pin = dir.path().join("pin.toml");
        let unpinned: String = EMPTY
            .lines()
            .map(|l| {
                if l.starts_with("revision =") {
                    "revision = \"\""
                } else {
                    l
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&pin, unpinned).unwrap();
        let out = dir.path().join("out.safetensors");
        let err = convert(&pin, dir.path(), None, &out).unwrap_err().to_string();
        assert!(err.contains("revision"), "{err}");
        let err = convert(&pin, dir.path(), Some(&"b".repeat(40)), &out)
            .unwrap_err()
            .to_string();
        assert!(err.contains("config.json"), "{err}");
    }
}
