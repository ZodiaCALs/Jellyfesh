//! Writes and checks `tests/contract/movement.json`: what each level of Settings › Appearance ›
//! Animations comes to, with the system's settings and Reduce Motion and Transparency, and where the two
//! springs of Lively are over time (ADR-0056). Every app has the rule in its own language, and the ones
//! whose toolkit has no springs the curve too; each replays this file. To accept a deliberate change, run
//! `UPDATE_GOLDEN=1 cargo test -p jf-ffi --test movement_contract` and review the diff.

use std::path::Path;

use jf_tokens::moving::{Level, Movement, Spring};
use serde_json::{Value, json};

fn rounded(value: f32) -> Value {
    json!((f64::from(value) * 10_000.0).round() / 10_000.0)
}

fn spring(name: &str, spring: Spring) -> Value {
    let samples: Vec<Value> = (0..=600)
        .step_by(20)
        .map(|ms| json!([ms, rounded(spring.at(ms as f32))]))
        .collect();
    json!({
        "name": name,
        "response_ms": spring.response,
        "bounce": rounded(spring.bounce),
        "damping_ratio": rounded(spring.damping_ratio()),
        "stiffness": rounded(spring.stiffness()),
        "settles_ms": spring.settles_ms(),
        "at": samples,
    })
}

fn contract() -> Value {
    let mut allowed = Vec::new();
    for (level, name) in [
        (Level::Lively, "lively"),
        (Level::Calm, "calm"),
        (Level::Off, "off"),
    ] {
        for system_none in [false, true] {
            for system_less in [false, true] {
                for reduce in [false, true] {
                    let movement = match Movement::of(level, system_less, system_none, reduce) {
                        Movement::Lively => "lively",
                        Movement::Calm => "calm",
                        Movement::Fades => "fades",
                        Movement::None => "none",
                    };
                    allowed.push(json!({
                        "animations": name,
                        "system_less": system_less,
                        "system_none": system_none,
                        "reduce_effects": reduce,
                        "movement": movement,
                    }));
                }
            }
        }
    }
    json!({
        "version": 1,
        "about": "How much an app moves (ADR-0056): what Settings.animations comes to when the system asks for less movement (system_less), has its animations turned off altogether (system_none), or Settings.reduce_effects is on; and the two springs of Lively, each from 0 to 1 as [ms, where it is]. Within 0.002 of these is right.",
        "allowed": allowed,
        "springs": [spring("standard", Spring::STANDARD), spring("snappy", Spring::SNAPPY)],
    })
}

#[test]
fn the_movement_contract_is_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/contract/movement.json");
    let text = serde_json::to_string_pretty(&contract()).unwrap() + "\n";
    if std::env::var("UPDATE_GOLDEN").is_ok_and(|v| v == "1") {
        std::fs::write(&path, &text).unwrap();
        return;
    }
    let found = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run with UPDATE_GOLDEN=1 to create it)", path.display()))
        .replace("\r\n", "\n");
    assert_eq!(
        serde_json::from_str::<Value>(&found).unwrap(),
        contract(),
        "{} is out of date: run UPDATE_GOLDEN=1 cargo test -p jf-ffi --test movement_contract and review the diff",
        path.display()
    );
}
