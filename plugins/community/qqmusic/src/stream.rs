//! Turning a track into a stream, only when QQ Music gives this account the
//! whole song.
//!
//! The song's details say which files it has (`file.size_*`) and its media
//! id; `vkey.GetVkeyServer` `CgiGetVkey` then answers, for each file asked
//! for by name (`M800<media id>.mp3`, …), a signed path (`purl`) when this
//! account may play that file, or nothing. The stream is one of the answer's
//! stream hosts (`sip`) plus that path.
//!
//! The plugin asks for the files of the chosen quality and below, best
//! first, and takes the first one the service grants, which is legitimate:
//! an account without a subscription often gets 128 kbit/s and not 320. It
//! refuses, with the reason, when nothing is granted, and never takes
//! anything but the file it asked for: the answer's `testfile2g` and
//! `testfilewifi` (previews) are never read, and a path for another file
//! than the one named is refused as a preview.
//!
//! Downloads (ADR-0025, allowed for this plugin by the owner for Jellyfesh
//! v0.0.10) take the very same file: only a whole song this account may
//! play, as the plain FLAC, MP3 or AAC file the service serves it. The
//! plugin never asks for the encrypted files of QQ Music's apps and never
//! decrypts anything.

use jf_plugin_sdk::prelude::*;
use serde_json::{Value, json};

use crate::api;
use crate::catalog;
use crate::items::Id;
use crate::model::{Files, Track, text};

/// How long a granted stream address is used before asking again.
const STREAM_LIFETIME_MS: u64 = 20 * 60 * 1000;
/// Used when the answer names no stream host the plugin knows.
const DEFAULT_STREAM_BASE: &str = "https://ws.stream.qqmusic.qq.com/";

/// A file kind the stream service hands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileKind {
    /// The file name's prefix.
    pub prefix: &'static str,
    /// Its extension.
    pub ext: &'static str,
    /// Codec hint.
    pub codec: &'static str,
    /// Nominal bit rate (none for lossless).
    pub kbps: Option<u32>,
}

/// QQ Music's master (臻品母带), a plain FLAC.
pub const MASTER: FileKind = FileKind {
    prefix: "AI00",
    ext: "flac",
    codec: "flac",
    kbps: None,
};
/// The Hi-Res FLAC.
pub const HIRES: FileKind = FileKind {
    prefix: "RS01",
    ext: "flac",
    codec: "flac",
    kbps: None,
};
pub const FLAC: FileKind = FileKind {
    prefix: "F000",
    ext: "flac",
    codec: "flac",
    kbps: None,
};
pub const MP3_320: FileKind = FileKind {
    prefix: "M800",
    ext: "mp3",
    codec: "mp3",
    kbps: Some(320),
};
pub const MP3_128: FileKind = FileKind {
    prefix: "M500",
    ext: "mp3",
    codec: "mp3",
    kbps: Some(128),
};
pub const AAC_96: FileKind = FileKind {
    prefix: "C400",
    ext: "m4a",
    codec: "aac",
    kbps: Some(96),
};

impl FileKind {
    /// The file's name for a media id.
    pub fn file_name(&self, media: &str) -> String {
        format!("{}{media}.{}", self.prefix, self.ext)
    }

    /// The file's size in bytes, as the song lists it (0: no such file).
    pub fn size(&self, files: &Files) -> u64 {
        match self.prefix {
            "AI00" => files.size_master(),
            "RS01" => files.size_hires,
            "F000" => files.size_flac,
            "M800" => files.size_320mp3,
            "M500" => files.size_128mp3,
            _ => files.size_96aac,
        }
    }

    fn exists(&self, files: &Files) -> bool {
        self.size(files) > 0
    }
}

/// The files to ask for, best first, for a level (API 1.4: Master is the
/// `AI00` master, Hi-Res the `RS01` FLAC, both plain files; their
/// encrypted forms are never asked for). When the song lists no sizes at
/// all, every kind of the level is asked for and the service decides.
pub fn candidates(level: StreamLevel, files: &Files) -> Vec<FileKind> {
    let order: &[FileKind] = match level {
        StreamLevel::Master => &[MASTER, HIRES, FLAC, MP3_320, MP3_128, AAC_96],
        StreamLevel::HiRes => &[HIRES, FLAC, MP3_320, MP3_128, AAC_96],
        StreamLevel::Lossless => &[FLAC, MP3_320, MP3_128, AAC_96],
        StreamLevel::High => &[MP3_320, MP3_128, AAC_96],
        StreamLevel::Normal => &[MP3_128, AAC_96],
        StreamLevel::Low => &[AAC_96, MP3_128],
    };
    if !files.any() {
        return order.to_vec();
    }
    order.iter().copied().filter(|kind| kind.exists(files)).collect()
}

/// What the service granted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grant {
    /// The path for this file kind.
    File(FileKind, String),
    /// Paths only for other files than the ones asked for: a preview.
    Preview,
    /// Nothing; the first non-zero result code, if any.
    Nothing(Option<i64>),
}

/// Reads the service's answer for the files asked for (`asked`, best first).
pub fn grant(data: &Value, asked: &[(FileKind, String)]) -> Grant {
    let infos = crate::model::list(data, "midurlinfo");
    let mut other_file = false;
    let mut result = None;
    for (index, (kind, name)) in asked.iter().enumerate() {
        let info = infos
            .iter()
            .find(|i| text(i, &["filename"]).as_deref() == Some(name.as_str()))
            .or_else(|| infos.get(index).filter(|i| text(i, &["filename"]).is_none()));
        let Some(info) = info else {
            continue;
        };
        if result.is_none() {
            result = info.get("result").and_then(Value::as_i64).filter(|r| *r != 0);
        }
        let Some(purl) = text(info, &["purl"]) else {
            continue;
        };
        let file = purl.split('?').next().unwrap_or_default();
        if file == name.as_str() {
            return Grant::File(*kind, purl);
        }
        other_file = true;
    }
    if other_file {
        Grant::Preview
    } else {
        Grant::Nothing(result)
    }
}

/// The message for a preview.
pub const PREVIEW: &str = "QQ Music offers your account only a preview of this track (it needs VIP or a \
     purchase). Jellyfesh plays whole tracks only.";

/// Why there is no stream, for the person and for later listings.
pub fn refusal(song: &Track, grant: &Grant) -> Unplayable {
    if matches!(grant, Grant::Preview) || song.pay.pay_play == 1 {
        return Unplayable {
            reason: UnplayableReason::Paywall,
            message: Some(if matches!(grant, Grant::Preview) {
                PREVIEW.into()
            } else {
                "This track needs a QQ Music subscription (VIP) or a purchase on your account.".into()
            }),
        };
    }
    Unplayable {
        reason: UnplayableReason::Unavailable,
        message: Some(match grant {
            Grant::Nothing(Some(code)) => format!(
                "QQ Music gives your account no stream for this track (code {code}); it may be unavailable, or \
                 limited to some regions."
            ),
            _ => {
                "QQ Music gives your account no stream for this track; it may be unavailable, or limited to \
                  some regions."
                    .into()
            }
        }),
    }
}

/// The first stream host in the answer the plugin trusts.
pub fn stream_base(data: &Value) -> String {
    crate::model::list(data, "sip")
        .iter()
        .filter_map(Value::as_str)
        .find_map(api::stream_base)
        .unwrap_or_else(|| DEFAULT_STREAM_BASE.to_string())
}

/// A whole file QQ Music grants this account.
#[derive(Debug, Clone)]
pub struct Granted {
    /// The song's details.
    pub song: Track,
    /// Which of its files.
    pub kind: FileKind,
    /// Where it is fetched (the stream host and the signed path).
    pub url: String,
}

/// What the file is for: the refusal for a preview says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Stream,
    Download,
}

/// The message for a preview when downloading.
pub const DOWNLOAD_PREVIEW: &str = "QQ Music offers your account only a preview of this track (it needs VIP or a \
     purchase). Jellyfesh downloads whole tracks only.";

/// Asks QQ Music for the best file of `quality` and below that it grants
/// this account. Refuses, with the reason in words, when it grants none
/// (remembering why, so later listings say so).
pub fn grant_for(item: &Item, level: StreamLevel, purpose: Purpose) -> Result<Granted> {
    let Some(Id::Track(mid)) = Id::parse(&item.id) else {
        return Err(PluginError::invalid_input("not a QQ Music track"));
    };
    let session = api::require_session()?;
    let song = catalog::song(mid)?;
    if !song.file.any() && song.file.media_mid.is_empty() {
        api::remember_refusal(
            mid,
            Unplayable {
                reason: UnplayableReason::Unavailable,
                message: Some(crate::items::NO_AUDIO.into()),
            },
        );
        return Err(PluginError::service(crate::items::NO_AUDIO));
    }
    let media = if song.file.media_mid.is_empty() {
        song.mid.clone()
    } else {
        song.file.media_mid.clone()
    };
    let asked: Vec<(FileKind, String)> = candidates(level, &song.file)
        .into_iter()
        .map(|kind| (kind, kind.file_name(&media)))
        .collect();
    if asked.is_empty() {
        return Err(PluginError::service(crate::items::NO_AUDIO));
    }
    let count = asked.len();
    let data = api::call_signed_in(
        "vkey.GetVkeyServer",
        "CgiGetVkey",
        json!({
            "guid": api::guid()?,
            "songmid": vec![mid; count],
            "songtype": vec![0; count],
            "uin": session.musicid.to_string(),
            "loginflag": 1,
            "platform": "20",
            "filename": asked.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(),
        }),
    )?;
    match grant(&data, &asked) {
        Grant::File(kind, purl) => Ok(Granted {
            url: api::physical(&format!("{}{purl}", stream_base(&data))),
            song,
            kind,
        }),
        refused => {
            let why = refusal(&song, &refused);
            let message = match (purpose, &refused) {
                (Purpose::Download, Grant::Preview) => DOWNLOAD_PREVIEW.to_string(),
                _ => why.message.clone().unwrap_or_default(),
            };
            api::remember_refusal(mid, why);
            Err(PluginError::service(message))
        }
    }
}

/// The API 1.4 level of a `playback.quality` (the 1.3 call).
pub fn level_of(quality: Quality) -> StreamLevel {
    match quality {
        Quality::Low => StreamLevel::Low,
        Quality::Normal => StreamLevel::Normal,
        Quality::High => StreamLevel::High,
        Quality::Lossless => StreamLevel::Lossless,
    }
}

/// `streaming.resolve-stream` (and `playback.resolve-stream`), at the level
/// Jellyfesh asks for (ADR-0026, ADR-0029; no quality setting any more).
pub fn resolve(item: &Item, level: StreamLevel) -> Result<StreamInfo> {
    let granted = grant_for(item, level, Purpose::Stream)?;
    let mut stream = StreamInfo::new(granted.url);
    stream.codec = Some(granted.kind.codec.to_string());
    stream.bitrate_kbps = granted.kind.kbps;
    stream.expires_at_ms = Some(clock::now_utc_ms() + STREAM_LIFETIME_MS);
    // Streamed for this account only; never kept.
    stream.cacheable = false;
    Ok(stream)
}

/// The streaming level whose files a download quality takes: Original is
/// the best file the account gets (the master, else the Hi-Res FLAC, else
/// the FLAC, when it may have them).
pub fn download_level(quality: DownloadQuality) -> StreamLevel {
    match quality {
        DownloadQuality::Original => StreamLevel::Master,
        DownloadQuality::High => StreamLevel::High,
        DownloadQuality::Normal => StreamLevel::Normal,
        DownloadQuality::Low => StreamLevel::Low,
    }
}

/// `download.download`: the same whole, plain file a stream would play, with
/// its container and size. Never a preview, never a song the account may
/// not play: the refusal says why in words.
pub fn download(item: &Item, quality: DownloadQuality) -> Result<DownloadInfo> {
    let granted = grant_for(item, download_level(quality), Purpose::Download)?;
    Ok(DownloadInfo {
        url: granted.url,
        headers: Vec::new(),
        container: granted.kind.ext.to_string(),
        size: Some(granted.kind.size(&granted.song.file)).filter(|size| *size > 0),
        // QQ Music's own encoding, not a file of the person's: Jellyfesh tags
        // it with the song's details and cover.
        original: false,
        file_name: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn files(value: Value) -> Files {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn asks_for_existing_files_best_first() {
        let all = files(
            json!({ "size_96aac": 1, "size_128mp3": 1, "size_320mp3": 1, "size_flac": 1,
                                "size_hires": 1, "size_new": [1, 0, "0"] }),
        );
        assert_eq!(
            candidates(StreamLevel::Master, &all),
            [MASTER, HIRES, FLAC, MP3_320, MP3_128, AAC_96]
        );
        assert_eq!(
            candidates(StreamLevel::HiRes, &all),
            [HIRES, FLAC, MP3_320, MP3_128, AAC_96]
        );
        assert_eq!(
            candidates(StreamLevel::Lossless, &all),
            [FLAC, MP3_320, MP3_128, AAC_96]
        );
        assert_eq!(candidates(StreamLevel::Low, &all), [AAC_96, MP3_128]);
        let no_flac = files(json!({ "size_128mp3": 1, "size_320mp3": 1 }));
        assert_eq!(candidates(StreamLevel::Master, &no_flac), [MP3_320, MP3_128]);
        assert_eq!(
            candidates(StreamLevel::Normal, &files(json!({}))),
            [MP3_128, AAC_96]
        );
        assert_eq!(MP3_320.file_name("0000Media"), "M8000000Media.mp3");
        assert_eq!(MASTER.file_name("0000Media"), "AI000000Media.flac");
        assert_eq!(HIRES.file_name("0000Media"), "RS010000Media.flac");
        assert_eq!(level_of(Quality::Lossless), StreamLevel::Lossless);
    }

    fn asked() -> Vec<(FileKind, String)> {
        vec![(MP3_320, "M800m.mp3".into()), (MP3_128, "M500m.mp3".into())]
    }

    #[test]
    fn takes_only_the_files_asked_for() {
        let granted = json!({ "midurlinfo": [
            { "filename": "M800m.mp3", "purl": "" },
            { "filename": "M500m.mp3", "purl": "M500m.mp3?vkey=v&guid=g" }
        ]});
        assert_eq!(
            grant(&granted, &asked()),
            Grant::File(MP3_128, "M500m.mp3?vkey=v&guid=g".into())
        );
        let other = json!({ "midurlinfo": [{ "filename": "M800m.mp3", "purl": "RS02m.mp3?vkey=v" }] });
        assert_eq!(grant(&other, &asked()), Grant::Preview);
        let none = json!({ "midurlinfo": [{ "filename": "M800m.mp3", "purl": "", "result": 104003 }],
                           "testfile2g": "RS02m.mp3?vkey=v" });
        assert_eq!(grant(&none, &asked()), Grant::Nothing(Some(104_003)));
        assert_eq!(grant(&json!({}), &asked()), Grant::Nothing(None));
    }

    #[test]
    fn explains_refusals() {
        let mut song = Track::default();
        assert_eq!(
            refusal(&song, &Grant::Nothing(None)).reason,
            UnplayableReason::Unavailable
        );
        assert!(
            refusal(&song, &Grant::Nothing(Some(5)))
                .message
                .unwrap()
                .contains("code 5")
        );
        assert_eq!(refusal(&song, &Grant::Preview).message.as_deref(), Some(PREVIEW));
        song.pay.pay_play = 1;
        assert_eq!(
            refusal(&song, &Grant::Nothing(None)).reason,
            UnplayableReason::Paywall
        );
    }

    #[test]
    fn downloads_take_plain_files_only() {
        let all = files(
            json!({ "size_96aac": 1, "size_128mp3": 1, "size_320mp3": 1, "size_flac": 1,
                                "size_hires": 1, "size_new": [1] }),
        );
        for quality in [
            DownloadQuality::Original,
            DownloadQuality::High,
            DownloadQuality::Normal,
            DownloadQuality::Low,
        ] {
            for kind in candidates(download_level(quality), &all) {
                // Never the apps' encrypted kinds (mflac, mgg): nothing to decrypt.
                assert!(["flac", "mp3", "m4a"].contains(&kind.ext), "{kind:?}");
            }
        }
        assert_eq!(download_level(DownloadQuality::Original), StreamLevel::Master);
        assert_eq!(download_level(DownloadQuality::Low), StreamLevel::Low);
        let sized =
            files(json!({ "size_320mp3": 8_000_000, "size_flac": 0, "size_hires": 5, "size_new": [7] }));
        assert_eq!((MP3_320.size(&sized), FLAC.size(&sized)), (8_000_000, 0));
        assert_eq!((HIRES.size(&sized), MASTER.size(&sized)), (5, 7));
    }

    #[test]
    fn picks_a_trusted_stream_host() {
        let data = json!({ "sip": ["http://aqqmusic.tc.qq.com/", "http://isure.stream.qqmusic.qq.com/"] });
        assert_eq!(stream_base(&data), "https://isure.stream.qqmusic.qq.com/");
        assert_eq!(stream_base(&json!({})), DEFAULT_STREAM_BASE);
    }
}
