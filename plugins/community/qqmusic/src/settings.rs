//! The plugin's settings (`settings.schema.json`). There is no quality
//! setting: streams use the level Jellyfesh asks for (ADR-0026), and a
//! `quality` left from version 0.1.2 is ignored.

use jf_community_common::quality::flag;
use jf_plugin_sdk::Result;
use serde_json::Value;

use crate::login::Way;

/// What the person chose.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// `sign_in_with`: whose QR code the sign-in shows, `wechat` or `qq`.
    pub sign_in_with: Way,
    /// `translations`: merge QQ Music's lyric translations in.
    pub translations: bool,
    /// `mock_origin`, only in test builds (`mock-service` feature): the test
    /// suite's mock service, which every request goes to instead of QQ Music.
    /// The published package's settings schema has no such setting, so the
    /// host would refuse it, and its allowlist could not reach it anyway.
    #[cfg(feature = "mock-service")]
    pub mock_origin: Option<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            sign_in_with: Way::WeChat,
            translations: true,
            #[cfg(feature = "mock-service")]
            mock_origin: None,
        }
    }
}

impl Settings {
    /// Reads the settings JSON.
    pub fn parse(value: &Value) -> Result<Settings> {
        Ok(Settings {
            sign_in_with: match value.get("sign_in_with").and_then(Value::as_str) {
                Some("qq") => Way::Qq,
                _ => Way::WeChat,
            },
            translations: flag(value, "translations", true),
            #[cfg(feature = "mock-service")]
            mock_origin: value
                .get("mock_origin")
                .and_then(Value::as_str)
                .map(|origin| origin.trim_end_matches('/').to_string())
                .filter(|origin| !origin.is_empty()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults() {
        let settings = Settings::parse(&json!({})).unwrap();
        assert_eq!(settings, Settings::default());
        assert!(settings.translations);
        // A quality left from version 0.1.2 changes nothing.
        let settings = Settings::parse(&json!({ "quality": "high", "translations": false })).unwrap();
        assert!(!settings.translations);
        for (text, way) in [("qq", Way::Qq), ("wechat", Way::WeChat), ("else", Way::WeChat)] {
            let settings = Settings::parse(&json!({ "sign_in_with": text })).unwrap();
            assert_eq!(settings.sign_in_with, way);
        }
    }
}
