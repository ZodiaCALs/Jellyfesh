//! Convert a synthetic published model, open it, embed, and compare with the
//! 64-bit reference.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use super::*;
use crate::{Conversion, Pooling, TextError, TextModel, convert};

const TEXTS: [&str; 5] = [
    "hello world",
    "我爱你",
    "hello",
    "ßßo hello world 我 爱 你",
    "hello world hello world hello world hello world hello world hello world hello world hello world",
];

fn options(max_tokens: usize) -> Conversion {
    Conversion {
        source: "synthetic@test".into(),
        max_tokens,
    }
}

fn converted(
    dir: &Path,
    pooling: &str,
    max_tokens: usize,
) -> (BTreeMap<String, Vec<f32>>, std::path::PathBuf) {
    let published = dir.join("published");
    std::fs::create_dir_all(&published).unwrap();
    let weights = write_published(&published, SMALL, pooling, 7);
    let out = dir.join("model.jf.safetensors");
    let config = convert(&published, &out, &options(max_tokens)).unwrap();
    assert_eq!((config.hidden, config.layers, config.position_offset), (64, 2, 2));
    (weights, out)
}

fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn the_converted_model_runs_as_the_reference_does() {
    let dir = tempfile::tempdir().unwrap();
    for pooling in ["cls", "mean"] {
        let (_, path) = converted(dir.path(), pooling, 16);
        let model = TextModel::open(&path).unwrap();
        assert_eq!(
            model.config().pooling,
            if pooling == "cls" {
                Pooling::Cls
            } else {
                Pooling::Mean
            }
        );
        assert_eq!(model.dimensions(), 64);
        let vectors = model.embed(&TEXTS, Some(1), &no_cancel()).unwrap();
        let exact = dequantized(&path, SMALL);
        for (text, got) in TEXTS.iter().zip(&vectors) {
            let ids = model.tokenize(text);
            assert!(
                ids.len() <= 16 && ids[0] == 0 && *ids.last().unwrap() == 2,
                "{ids:?}"
            );
            let want = reference(&exact, SMALL, &ids, pooling == "mean");
            let worst = got
                .iter()
                .zip(&want)
                .map(|(g, w)| (f64::from(*g) - w).abs())
                .fold(0.0, f64::max);
            assert!(worst < 1e-4, "{pooling} {text:?}: off by {worst}");
            let length: f32 = got.iter().map(|v| v * v).sum();
            assert!((length - 1.0).abs() < 1e-4);
        }
    }
}

#[test]
fn quantization_keeps_the_vectors() {
    let dir = tempfile::tempdir().unwrap();
    let (weights, path) = converted(dir.path(), "cls", 32);
    let model = TextModel::open(&path).unwrap();
    let original = widened(&weights);
    let exact = dequantized(&path, SMALL);
    for text in TEXTS {
        let ids = model.tokenize(text);
        let similarity = cosine(
            &reference(&original, SMALL, &ids, false),
            &reference(&exact, SMALL, &ids, false),
        );
        assert!(similarity > 0.98, "{text:?}: {similarity}");
    }
}

#[test]
fn threads_and_repeats_give_the_same_vectors() {
    let dir = tempfile::tempdir().unwrap();
    let (_, path) = converted(dir.path(), "cls", 16);
    let model = TextModel::open(&path).unwrap();
    let one = model.embed(&TEXTS, Some(1), &no_cancel()).unwrap();
    let three = model.embed(&TEXTS, Some(3), &no_cancel()).unwrap();
    assert_eq!(one, three);
    assert_eq!(one, model.embed(&TEXTS, Some(1), &no_cancel()).unwrap());
    assert!(model.embed(&[], None, &no_cancel()).unwrap().is_empty());
    // Different texts, different vectors.
    assert_ne!(one[0], one[1]);
}

#[test]
fn cancelling_stops_it() {
    let dir = tempfile::tempdir().unwrap();
    let (_, path) = converted(dir.path(), "cls", 16);
    let model = TextModel::open(&path).unwrap();
    let cancel = AtomicBool::new(true);
    assert_eq!(model.embed(&TEXTS, Some(1), &cancel), Err(TextError::Cancelled));
    assert_eq!(model.embed(&TEXTS, Some(2), &cancel), Err(TextError::Cancelled));
}

#[test]
fn conversion_is_byte_for_byte_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let (_, first) = converted(dir.path(), "cls", 16);
    let again = dir.path().join("again.safetensors");
    convert(&dir.path().join("published"), &again, &options(16)).unwrap();
    assert_eq!(std::fs::read(&first).unwrap(), std::fs::read(&again).unwrap());
}

#[test]
fn refuses_what_it_cannot_run() {
    let dir = tempfile::tempdir().unwrap();
    let published = dir.path().join("published");
    std::fs::create_dir_all(&published).unwrap();
    write_published(&published, SMALL, "cls", 7);
    let out = dir.path().join("out.safetensors");
    let fails_with = |expected: &str| {
        let err = convert(&published, &out, &options(16)).unwrap_err().to_string();
        assert!(err.contains(expected), "{expected:?} not in {err:?}");
    };
    let edit_json = |file: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let path = published.join(file);
        let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        edit(&mut json);
        std::fs::write(&path, json.to_string()).unwrap();
    };

    edit_json("config.json", &|j| j["model_type"] = "bert".into());
    fails_with("model type");
    edit_json("config.json", &|j| j["model_type"] = "xlm-roberta".into());

    edit_json("config.json", &|j| j["hidden_act"] = "relu".into());
    fails_with("activation");
    edit_json("config.json", &|j| j["hidden_act"] = "gelu".into());

    edit_json("tokenizer.json", &|j| j["model"]["type"] = "BPE".into());
    fails_with("unigram");
    edit_json("tokenizer.json", &|j| j["model"]["type"] = "Unigram".into());

    edit_json("tokenizer.json", &|j| {
        j["pre_tokenizer"] = serde_json::json!({ "type": "Whitespace" })
    });
    fails_with("▁");
    edit_json("tokenizer.json", &|j| *j = tokenizer_json());

    edit_json("1_Pooling/config.json", &|j| {
        j["pooling_mode_mean_tokens"] = true.into()
    });
    fails_with("pools");
    edit_json("1_Pooling/config.json", &|j| {
        j["pooling_mode_mean_tokens"] = false.into()
    });

    // The longest input must fit the positions (40 − 2).
    let err = convert(&published, &out, &options(39)).unwrap_err().to_string();
    assert!(err.contains("sizes"), "{err}");

    // A missing tensor, a wrong shape, a value that is not a number.
    let mut weights = write_published(&published, SMALL, "cls", 7);
    let rewrite = |weights: &BTreeMap<String, Vec<f32>>, shapes: &dyn Fn(&str) -> Vec<usize>| {
        let mut file = Writer::new();
        for (name, values) in weights {
            file.add_f32(name, &shapes(name), values).unwrap();
        }
        file.write(&published.join("model.safetensors")).unwrap();
    };
    let shape = |name: &str| super::published_shape(name, SMALL);
    let bias = weights.remove("encoder.layer.1.output.dense.bias").unwrap();
    rewrite(&weights, &shape);
    fails_with("encoder.layer.1.output.dense.bias");
    weights.insert("encoder.layer.1.output.dense.bias".into(), bias);
    weights
        .get_mut("encoder.layer.0.attention.self.key.weight")
        .unwrap()[5] = f32::NAN;
    rewrite(&weights, &shape);
    fails_with("not a number");
    weights
        .get_mut("encoder.layer.0.attention.self.key.weight")
        .unwrap()[5] = 0.0;
    rewrite(&weights, &|name: &str| {
        if name == "embeddings.LayerNorm.bias" {
            vec![8, 8]
        } else {
            shape(name)
        }
    });
    fails_with("embeddings.LayerNorm.bias");

    // Prefixed names (as in a checkpoint with a head) convert too.
    let mut file = Writer::new();
    for (name, values) in &weights {
        file.add_f32(&format!("roberta.{name}"), &shape(name), values)
            .unwrap();
    }
    file.write(&published.join("model.safetensors")).unwrap();
    convert(&published, &out, &options(16)).unwrap();
}

#[test]
fn opening_checks_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let (_, path) = converted(dir.path(), "cls", 16);
    // The published file is safetensors but not our model.
    let err = TextModel::open(&dir.path().join("published").join("model.safetensors")).unwrap_err();
    assert!(err.to_string().contains("format"), "{err}");
    assert!(matches!(
        TextModel::open(&dir.path().join("missing")),
        Err(TextError::Io(_))
    ));
    // A file cut short loses its tensors.
    let bytes = std::fs::read(&path).unwrap();
    let cut = dir.path().join("cut.safetensors");
    std::fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    assert!(TextModel::open(&cut).is_err());
}

/// The real model's sizes with made-up weights: how long one text of 256
/// tokens takes. `cargo test -p jf-text --release -- --ignored --nocapture`.
#[test]
#[ignore = "a timing, not a check"]
fn speed_of_a_full_size_encoder() {
    let full = Dims {
        hidden: 384,
        heads: 12,
        intermediate: 1536,
        layers: 6,
        vocab: 24,
        max_positions: 514,
    };
    let dir = tempfile::tempdir().unwrap();
    let published = dir.path().join("published");
    std::fs::create_dir_all(&published).unwrap();
    write_published(&published, full, "cls", 11);
    let out = dir.path().join("full.safetensors");
    convert(&published, &out, &options(256)).unwrap();
    let model = TextModel::open(&out).unwrap();
    let long = "hello world ".repeat(200);
    let texts: Vec<&str> = (0..8).map(|_| long.as_str()).collect();
    assert_eq!(model.tokenize(&long).len(), 256);
    for threads in [1, crate::default_threads()] {
        let start = std::time::Instant::now();
        model.embed(&texts, Some(threads), &no_cancel()).unwrap();
        let per_text = start.elapsed() / texts.len() as u32;
        println!("{threads} thread(s): {per_text:?} per 256-token text");
    }
}
