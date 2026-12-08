//! Allow Unofficial Plugins in Jellyfesh Web (ADR-0033): the page keeps the switch and hands every
//! change to jf-web, which answers with the core's rule (`jf_plugin_model::community::Switch`).

#![cfg(not(target_arch = "wasm32"))]

use jf_web::community_switch;
use serde_json::{Value, json};

fn apply(state: &Value, action: &str) -> Value {
    serde_json::from_str(&community_switch(&state.to_string(), action).unwrap()).unwrap()
}

#[test]
fn the_switch_is_off_until_its_one_warning_and_then_allows_every_unofficial_plugin() {
    // Nothing kept yet: off, with the warning to show first.
    let fresh: Value = serde_json::from_str(&community_switch("", "restore").unwrap()).unwrap();
    assert_eq!(fresh["switch"], json!({"on": false, "warning_accepted": false}));
    assert_eq!(fresh["warning_due"], true);
    assert_eq!(fresh["refusal"], Value::Null);

    // Turning it on before the warning is refused: it stays off.
    let refused = apply(&fresh["switch"], "on");
    assert_eq!(refused["refusal"], "WarningFirst");
    assert_eq!(refused["switch"], fresh["switch"]);
    assert_eq!(refused["turned_on"], false);

    // The warning accepted: on, and every unofficial plugin turns on.
    let on = apply(&fresh["switch"], "accept");
    assert_eq!(on["switch"], json!({"on": true, "warning_accepted": true}));
    assert_eq!(
        (&on["turned_on"], &on["turned_off"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(on["warning_due"], false);

    // Off again: they all stop; the warning stays accepted.
    let off = apply(&on["switch"], "off");
    assert_eq!(off["switch"], json!({"on": false, "warning_accepted": true}));
    assert_eq!(off["turned_off"], true);
    assert_eq!(off["warning_due"], false);

    // On again, with no second warning.
    let again = apply(&off["switch"], "on");
    assert_eq!(again["refusal"], Value::Null);
    assert_eq!(again["turned_on"], true);

    // As kept, at the next visit: unchanged.
    let kept = apply(&again["switch"], "restore");
    assert_eq!(kept["switch"], again["switch"]);
    assert_eq!(
        (&kept["turned_on"], &kept["turned_off"]),
        (&json!(false), &json!(false))
    );
}

#[test]
fn an_earlier_pages_switch_waits_for_the_one_warning() {
    // Allow Community Plugins from before ADR-0033: on, without this warning.
    let earlier = apply(&json!({"on": true}), "restore");
    assert_eq!(earlier["switch"], json!({"on": false, "warning_accepted": false}));
    assert_eq!(earlier["turned_off"], true);
    assert_eq!(earlier["warning_due"], true);
}
