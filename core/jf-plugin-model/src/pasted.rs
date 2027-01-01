//! Cookies as a person pastes them, for the sign-in with cookies (`[cookie_import]`).
//!
//! Every browser shows a cookie in another way, and hardly any of them is the `Cookie:` header a
//! program would ask for. [`cookies`] finds the ones a plugin named in whatever was copied:
//!
//! * a `Cookie:` header or `Set-Cookie:` lines, alone or among other headers;
//! * a request copied as cURL (`-H 'cookie: …'`, `-b '…'`);
//! * a row of the browser's own table of cookies (the name, a tab, the value, …), or the whole table;
//! * a `cookies.txt` file;
//! * the JSON a cookie extension writes: a list of objects with `name` and `value`, or one object of
//!   names and values;
//! * the value alone, when the plugin asks for exactly one cookie.
//!
//! A value is taken whole or not at all, so a cookie that was cut on the way never signs anyone in as
//! nobody. Only the named cookies are read; everything else that was pasted is left alone.

use serde_json::Value;
use zeroize::Zeroize;

/// The shortest text that may be a cookie's value on its own.
const SHORTEST_ALONE: usize = 8;

/// The cookies `names` asks for that `text` has, each with its value, in the order of `names`.
pub fn cookies(text: &str, names: &[String]) -> Vec<(String, String)> {
    let text = text.trim();
    if let Some(found) = from_json(text, names) {
        return found;
    }
    let found: Vec<(String, String)> = names
        .iter()
        .filter_map(|name| Some((name.clone(), after_name(text, name)?.to_string())))
        .collect();
    match names {
        [only] if found.is_empty() => alone(text, only)
            .map(|value| (only.clone(), value.to_string()))
            .into_iter()
            .collect(),
        _ => found,
    }
}

/// What to say when [`cookies`] finds none of `names`.
pub fn missing(names: &[String]) -> String {
    match names {
        [only] => format!(
            "There is no {only} cookie in what you pasted. Copy its value in your browser and paste it here."
        ),
        _ => format!(
            "None of these cookies are in what you pasted: {}. Copy them in your browser and paste them here.",
            names.join(", ")
        ),
    }
}

/// The bytes a cookie's value may have (RFC 6265).
fn in_value(byte: u8) -> bool {
    (0x21..0x7f).contains(&byte) && !matches!(byte, b'"' | b',' | b';' | b'\\')
}

fn is_value(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(in_value)
}

/// The bytes that go on a cookie's name, so `MUSIC_U` is not found inside `MUSIC_USER` or `X-MUSIC_U`.
fn in_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'%' | b'$' | b'!' | b'#' | b'~')
}

/// The value next to the first `name` in `text` that has one.
fn after_name<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.match_indices(name)
        .filter(|(at, _)| *at == 0 || !in_name(text.as_bytes()[at - 1]))
        .find_map(|(at, _)| value_at(&text[at + name.len()..]))
}

/// The value at the start of `rest`, which follows a cookie's name: after `=`, a tab or spaces (a
/// table's row), or a colon (`MUSIC_U:"…"`, as Firefox copies one).
fn value_at(rest: &str) -> Option<&str> {
    let rest = rest.strip_prefix(['"', '\'']).unwrap_or(rest);
    let after = rest.trim_start_matches([' ', '\t']);
    let value = match after.strip_prefix(['=', ':']) {
        Some(value) => value.trim_start_matches([' ', '\t']),
        None if after.len() < rest.len() => after,
        None => return None,
    };
    let value = value.strip_prefix(['"', '\'']).unwrap_or(value);
    let end = value.bytes().position(|b| !in_value(b)).unwrap_or(value.len());
    let (value, then) = value.split_at(end);
    // A value ends where the cookie does; anything else in it means that it is not one.
    if !(then.is_empty() || then.starts_with([';', '"', ' ', '\t', '\r', '\n'])) {
        return None;
    }
    // The quotes of a shell around the whole header are not the value's: `'…'`, or `^"…^"` in Windows'
    // command prompt.
    let value = value.strip_suffix('\'').unwrap_or(value);
    let value = match then.starts_with('"') {
        true => value.strip_suffix('^').unwrap_or(value),
        false => value,
    };
    is_value(value).then_some(value)
}

/// The whole text as the value of the one cookie asked for: a single word that names nothing itself.
fn alone<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let value = text.trim_matches(['"', '\'']);
    let word = value.trim_end_matches('=');
    let fits = value.len() >= SHORTEST_ALONE
        && is_value(value)
        && !word.contains('=')
        && !value.contains("://")
        && !value.starts_with(name);
    fits.then_some(value)
}

/// What a cookie extension writes: a list of cookies (also under `cookies`), or one object of names
/// and values. `None`: not such JSON.
fn from_json(text: &str, names: &[String]) -> Option<Vec<(String, String)>> {
    if !text.starts_with(['[', '{']) {
        return None;
    }
    let mut value: Value = serde_json::from_str(text).ok()?;
    let list = match &value {
        Value::Array(list) => Some(list),
        Value::Object(map) => map.get("cookies").and_then(Value::as_array),
        _ => None,
    };
    let value_of = |name: &String| match list {
        Some(list) => list
            .iter()
            .filter(|cookie| cookie["name"].as_str() == Some(name))
            .find_map(|cookie| cookie["value"].as_str().filter(|v| is_value(v))),
        None => value[name.as_str()].as_str().filter(|v| is_value(v)),
    };
    let found = names
        .iter()
        .filter_map(|name| Some((name.clone(), value_of(name)?.to_string())))
        .collect();
    wipe(&mut value);
    Some(found)
}

/// Overwrites every text in `value` before it is freed: the other cookies are someone's sign-ins too.
fn wipe(value: &mut Value) {
    match value {
        Value::String(text) => text.zeroize(),
        Value::Array(list) => list.iter_mut().for_each(wipe),
        Value::Object(map) => map.values_mut().for_each(wipe),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An invented session value of the usual shape.
    const SESSION: &str = "00ABCDEF0123456789abcdef-_.~%2B/A1==";

    fn one(text: &str) -> Option<String> {
        let mut found = cookies(text, &["MUSIC_U".to_string()]);
        assert!(found.len() <= 1, "{found:?}");
        found.pop().map(|(name, value)| {
            assert_eq!(name, "MUSIC_U");
            value
        })
    }

    #[test]
    fn whatever_a_browser_copies() {
        for text in [
            // Headers.
            format!("Cookie: NMTID=1; MUSIC_U={SESSION}; __csrf=2"),
            format!("cookie:MUSIC_U={SESSION}"),
            format!("MUSIC_U={SESSION};"),
            format!("  MUSIC_U = {SESSION}  "),
            format!("accept: */*\r\ncookie: a=b; MUSIC_U={SESSION}\r\nuser-agent: Example 1.0"),
            format!("Set-Cookie: NMTID=1; Path=/\nSet-Cookie: MUSIC_U={SESSION}; Path=/; HttpOnly"),
            // A request as cURL: Unix shells, then Windows' command prompt.
            format!(
                "curl 'https://music.example.com/' \\\n  -H 'accept: */*' \\\n  -H 'cookie: a=b; MUSIC_U={SESSION}' \\\n  --compressed"
            ),
            format!("curl 'https://music.example.com/' -b 'MUSIC_U={SESSION}; a=b'"),
            format!(
                "curl ^\"https://music.example.com/^\" ^\r\n  -b ^\"a=b; MUSIC_U={SESSION}^\" ^\r\n  -H ^\"accept: */*^\""
            ),
            // The table of cookies in Chrome, Edge and Safari, and Firefox's.
            format!("MUSIC_U\t{SESSION}\t.music.example.com\t/\t2027-06-29T00:00:00.000Z\t520\t✓"),
            format!("NMTID\t1\t.example.com\nMUSIC_U\t{SESSION}\t.example.com\n__csrf\t2\t.example.com"),
            format!("MUSIC_U:\"{SESSION}\""),
            // cookies.txt.
            format!(
                "# Netscape HTTP Cookie File\n.example.com\tTRUE\t/\tTRUE\t1798502400\tMUSIC_U\t{SESSION}\n"
            ),
            // Extensions.
            format!(
                r#"[{{"domain":".example.com","name":"NMTID","value":"1"}},{{"name":"MUSIC_U","value":"{SESSION}"}}]"#
            ),
            format!(r#"{{"cookies":[{{"name":"MUSIC_U","value":"{SESSION}"}}]}}"#),
            format!(r#"{{ "MUSIC_U": "{SESSION}", "__csrf": "2" }}"#),
            // The value alone.
            SESSION.to_string(),
            format!("\"{SESSION}\"\n"),
        ] {
            assert_eq!(one(&text).as_deref(), Some(SESSION), "{text}");
        }
    }

    #[test]
    fn what_is_not_the_cookie_is_not_taken() {
        for text in [
            "",
            "hello",
            "MUSIC_U",
            "MUSIC_U=",
            "MUSIC_U=; a=b",
            "MUSIC_USER=0123456789",
            "X-MUSIC_U=0123456789",
            "__csrf=0123456789",
            "https://music.example.com/",
            "two words 0123456789",
            // Cut or damaged on the way.
            "MUSIC_U=0123…",
            "MUSIC_U=0123,4567",
            "MUSIC_U=01\\23",
            "[1, 2",
            r#"[{"name":"MUSIC_U","value":""},{"name":"MUSIC_U","value":7}]"#,
            r#"{"music_u":"0123456789"}"#,
            "[]",
        ] {
            assert_eq!(one(text), None, "{text:?}");
        }
        // The first one that has a value counts.
        assert_eq!(one("MUSIC_U=; MUSIC_U=abc").as_deref(), Some("abc"));
        assert_eq!(one("MUSIC_U=first; MUSIC_U=second").as_deref(), Some("first"));
    }

    #[test]
    fn several_cookies_come_in_the_plugins_order_and_never_from_a_value_alone() {
        let names = ["uin".to_string(), "qm_keyst".to_string()];
        assert_eq!(
            cookies("qm_keyst=Q_H_L_1; uin=o0123; other=2", &names),
            [
                ("uin".to_string(), "o0123".to_string()),
                ("qm_keyst".to_string(), "Q_H_L_1".to_string())
            ]
        );
        assert_eq!(cookies("uin=o0123", &names).len(), 1);
        assert!(cookies(SESSION, &names).is_empty());
        assert!(cookies(SESSION, &[]).is_empty());
    }
}
