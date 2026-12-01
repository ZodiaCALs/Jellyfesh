//! Streaming quality (ADR-0026), as the core decides it:
//!
//! * the setting is [`StreamingQuality`]: Auto, Master, Hi-Res, Lossless,
//!   High, Normal or Low, `Auto` by default (`jf_core::StreamingQuality`, the
//!   same JSON; Master and Hi-Res from API 1.4, ADR-0029 §2);
//! * [`level`]: Auto asks for Lossless, or for High on a connection the
//!   platform reports as metered; the others ask for themselves. The page
//!   then steps down while the browser cannot play a format
//!   (`rules::next_quality`);
//! * [`menu`]: the quality menu's levels for what plays: Auto, then the
//!   levels the source's manifest lists (`content_policy.qualities`, best
//!   first); none for a file ("Files play as they are.") or a source that
//!   lists none ("Quality is set in {Service}.");
//! * [`request`]: how a source is asked for a level, as the core's host asks
//!   it: fitted to the levels it lists ([`fit`]), through the `streaming`
//!   export of API 1.4 when it lists Hi-Res or Master, else through
//!   `playback` at the nearest level it knows (ADR-0029 §2).

use jf_plugin_model::{ContentPolicy, Quality};
use serde::{Deserialize, Serialize};

/// Streaming Quality (Settings › Playback › Streaming and the bar's menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamingQuality {
    /// Lossless, or High on a metered connection.
    #[default]
    Auto,
    Master,
    HiRes,
    Lossless,
    High,
    Normal,
    Low,
}

impl StreamingQuality {
    /// The level a source's own quality is in the menu.
    pub fn of(quality: Quality) -> StreamingQuality {
        match quality {
            Quality::Master => StreamingQuality::Master,
            Quality::HiRes => StreamingQuality::HiRes,
            Quality::Lossless => StreamingQuality::Lossless,
            Quality::High => StreamingQuality::High,
            Quality::Normal => StreamingQuality::Normal,
            Quality::Low => StreamingQuality::Low,
        }
    }
}

/// What a source is asked for with `setting` (`metered`: the connection is).
pub fn level(setting: StreamingQuality, metered: bool) -> Quality {
    match setting {
        StreamingQuality::Auto if metered => Quality::High,
        StreamingQuality::Auto | StreamingQuality::Lossless => Quality::Lossless,
        StreamingQuality::Master => Quality::Master,
        StreamingQuality::HiRes => Quality::HiRes,
        StreamingQuality::High => Quality::High,
        StreamingQuality::Normal => Quality::Normal,
        StreamingQuality::Low => Quality::Low,
    }
}

/// Why the quality menu offers no levels; the page words it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QualityNote {
    /// The library's songs and dropped files: "Files play as they are."
    FilesPlayAsTheyAre,
    /// A source that lists no levels: "Quality is set in {service}."
    SetInService { service: String },
}

/// The quality menu for what plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Menu {
    /// Auto, then the source's levels best first; empty when there is no
    /// choice.
    pub qualities: Vec<StreamingQuality>,
    /// Why `qualities` is empty.
    pub note: Option<QualityNote>,
}

/// The menu for a source's stream (its name and content policy), or for a
/// file (`None`).
pub fn menu(source: Option<(&str, &ContentPolicy)>) -> Menu {
    let Some((name, policy)) = source else {
        return Menu {
            qualities: Vec::new(),
            note: Some(QualityNote::FilesPlayAsTheyAre),
        };
    };
    if policy.qualities.is_empty() {
        return Menu {
            qualities: Vec::new(),
            note: Some(QualityNote::SetInService {
                service: name.to_owned(),
            }),
        };
    }
    let mut levels = policy.qualities.clone();
    // Best first, once each (the manifest's order does not matter).
    levels.sort_by_key(|q| rank(*q));
    levels.dedup();
    let mut qualities = vec![StreamingQuality::Auto];
    qualities.extend(levels.into_iter().map(StreamingQuality::of));
    Menu {
        qualities,
        note: None,
    }
}

/// The level asked of a source, as the core fits it: the level itself when
/// the source lists it (or lists no levels), else the best level it lists
/// below it, else the lowest it lists.
pub fn fit(level: Quality, offered: &[Quality]) -> Quality {
    if offered.is_empty() || offered.contains(&level) {
        return level;
    }
    let below = offered
        .iter()
        .copied()
        .filter(|l| rank(*l) > rank(level))
        .min_by_key(|l| rank(*l));
    let lowest = || offered.iter().copied().max_by_key(|l| rank(*l));
    below.or_else(lowest).unwrap_or(level)
}

/// How a source is asked for its stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StreamRequest {
    /// Through the `streaming` export (API 1.4); else through `playback`.
    pub streaming: bool,
    /// The level to ask for; through `playback`, never above Lossless.
    pub quality: Quality,
}

/// How a source whose manifest declares `api_version` (`(major, minor)`) and
/// lists `offered` is asked for `level` (ADR-0029 §2). A plugin of API 1.4 or
/// later that lists Hi-Res or Master exports `streaming`, which is asked for
/// the levels the plugin lists; every other plugin is asked through
/// `playback`, where Hi-Res and Master become Lossless.
pub fn request(level: Quality, api_version: (u64, u64), offered: &[Quality]) -> StreamRequest {
    let quality = fit(level, offered);
    let streams = api_version >= (1, 4) && offered.iter().any(|q| q.is_beyond_lossless());
    if streams && offered.contains(&quality) {
        StreamRequest {
            streaming: true,
            quality,
        }
    } else {
        StreamRequest {
            streaming: false,
            quality: quality.known_before_1_4(),
        }
    }
}

/// A manifest's `api_version` (`"1.4"`) as `(major, minor)`; `(1, 0)` when it
/// cannot be read (the package was checked when it was installed).
pub fn api_version(text: &str) -> (u64, u64) {
    let parsed = text
        .split_once('.')
        .and_then(|(major, minor)| Some((major.parse().ok()?, minor.parse().ok()?)));
    parsed.unwrap_or((1, 0))
}

/// The best of a source's levels ("Streaming up to {level}").
pub fn best(levels: &[Quality]) -> Option<Quality> {
    levels.iter().copied().min_by_key(|q| rank(*q))
}

fn rank(quality: Quality) -> u8 {
    match quality {
        Quality::Master => 0,
        Quality::HiRes => 1,
        Quality::Lossless => 2,
        Quality::High => 3,
        Quality::Normal => 4,
        Quality::Low => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_is_lossless_unless_metered() {
        assert_eq!(level(StreamingQuality::Auto, false), Quality::Lossless);
        assert_eq!(level(StreamingQuality::Auto, true), Quality::High);
        assert_eq!(level(StreamingQuality::Low, true), Quality::Low);
        assert_eq!(level(StreamingQuality::Lossless, true), Quality::Lossless);
        assert_eq!(StreamingQuality::default(), StreamingQuality::Auto);
        assert_eq!(
            serde_json::to_string(&StreamingQuality::Normal).unwrap(),
            "\"normal\""
        );
    }

    #[test]
    fn the_menu_offers_auto_then_the_sources_levels() {
        let files = menu(None);
        assert!(files.qualities.is_empty());
        assert_eq!(files.note, Some(QualityNote::FilesPlayAsTheyAre));
        let none = ContentPolicy::default();
        assert_eq!(
            menu(Some(("Spotify", &none))).note,
            Some(QualityNote::SetInService {
                service: "Spotify".into()
            })
        );
        let policy = ContentPolicy {
            qualities: vec![Quality::Low, Quality::Lossless, Quality::High, Quality::Low],
            ..ContentPolicy::default()
        };
        let menu = menu(Some(("Jellyfin", &policy)));
        assert_eq!(
            menu.qualities,
            [
                StreamingQuality::Auto,
                StreamingQuality::Lossless,
                StreamingQuality::High,
                StreamingQuality::Low
            ]
        );
        assert_eq!(menu.note, None);
        assert_eq!(
            serde_json::to_value(QualityNote::SetInService { service: "X".into() }).unwrap(),
            serde_json::json!({"kind": "set_in_service", "service": "X"})
        );
    }

    #[test]
    fn a_level_is_fitted_to_the_levels_a_source_lists() {
        use Quality::*;
        let offered = [Lossless, High, Low];
        assert_eq!(fit(High, &offered), High);
        assert_eq!(fit(Normal, &offered), Low, "the best below");
        assert_eq!(fit(Lossless, &[High, Normal]), High);
        assert_eq!(
            fit(Low, &[Lossless, High]),
            High,
            "nothing below: the lowest listed"
        );
        assert_eq!(fit(Normal, &[]), Normal, "no levels listed: as asked");
        let top = [Master, HiRes, Lossless, High];
        assert_eq!(fit(Master, &top), Master);
        assert_eq!(fit(Master, &[HiRes, Lossless]), HiRes, "the best below");
        assert_eq!(fit(HiRes, &[Master, Lossless]), Lossless);
        assert_eq!(fit(Low, &[Master]), Master, "nothing below: the lowest listed");
    }

    #[test]
    fn hi_res_and_master_go_through_streaming_only_for_plugins_that_list_them() {
        use Quality::*;
        let qq = [Master, HiRes, Lossless, High, Normal, Low];
        for level in qq {
            assert_eq!(
                request(level, (1, 4), &qq),
                StreamRequest {
                    streaming: true,
                    quality: level
                },
                "a 1.4 plugin that lists Hi-Res or Master is asked through streaming"
            );
        }
        assert_eq!(
            request(Master, (1, 4), &[HiRes, Lossless]),
            StreamRequest {
                streaming: true,
                quality: HiRes
            }
        );
        // A 1.3 plugin (Subsonic) never sees the new levels.
        let subsonic = [Lossless, High, Normal, Low];
        for level in [Master, HiRes, Lossless] {
            assert_eq!(
                request(level, (1, 3), &subsonic),
                StreamRequest {
                    streaming: false,
                    quality: Lossless
                }
            );
        }
        assert_eq!(request(High, (1, 3), &subsonic).quality, High);
        // A 1.4 plugin without the new levels keeps playback.
        assert_eq!(
            request(Master, (1, 4), &subsonic),
            StreamRequest {
                streaming: false,
                quality: Lossless
            }
        );
        // A plugin that lists no levels is asked as before, at most Lossless.
        assert_eq!(
            request(HiRes, (1, 2), &[]),
            StreamRequest {
                streaming: false,
                quality: Lossless
            }
        );
    }

    #[test]
    fn api_versions_read_as_numbers() {
        assert_eq!(api_version("1.4"), (1, 4));
        assert_eq!(api_version("1.10"), (1, 10));
        assert!(api_version("1.10") > (1, 4));
        assert_eq!(api_version("one"), (1, 0));
    }
}
