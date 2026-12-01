//! Discover and details (plugin API 1.2, ADR-0022), from the web player's
//! own calls on u.y.qq.com:
//!
//! * Discover: recommended playlists (`playlist.HotRecommendServer`
//!   `get_hot_recommend`, the home page's playlists; the account's own
//!   picks when signed in), new songs (`newsong.NewSongServer`
//!   `get_new_song_info`, the latest of every region), new albums
//!   (`newalbum.NewAlbumServer` `get_new_album_info`, mainland releases) and
//!   the charts (`musicToplist.ToplistInfoServer` `GetAll`). A chart
//!   (`qqm:top:<id>`) lists its songs through `GetDetail` for its current
//!   period, which `GetAll` names.
//! * Details: a song's language, genre, release date, lyricist, composer
//!   and notes (the `info` of `music.pf_song_detail_svr`
//!   `get_song_detail_yqq`), an album's notes, release date, genre,
//!   language and company (`music.musichallAlbum.AlbumInfoServer`
//!   `GetAlbumDetail`), a playlist's description, tags and listens
//!   (`music.srfDissInfo.aiDissInfo` `uniform_get_Dissinfo`), a singer's
//!   biography, genre, other name, birthday and region
//!   (`music.musichallSinger.SingerInfoInter` `GetSingerDetail`, as the web
//!   singer page asks), and a chart's introduction, listens and last update.
//! * Comments on songs, albums and charts, read-only
//!   (`music.globalComment.CommentRead`: `GetHotCommentList` with the first
//!   page, then `GetNewCommentList` page by page, by the item's numeric id).
//! * No word timing: QQ Music sends it only as the app's encrypted QRC,
//!   which the plugin does not decrypt.

use std::cell::RefCell;

use jf_community_common::{entities, paging};
use jf_plugin_sdk::prelude::*;
use serde_json::{Value, json};

use crate::api;
use crate::items::{self, Id};
use crate::model::{self, list, number, text};

/// Items on a Discover shelf.
const SHELF: usize = 30;
/// The large picture of details.
const LARGE: u32 = 800;
/// How long the chart list is kept (ms).
const CHARTS_TTL_MS: u64 = 10 * 60 * 1000;

thread_local! {
    /// The chart list and when it was read.
    static CHARTS: RefCell<Option<(u64, Vec<Chart>)>> = const { RefCell::new(None) };
}

/// One chart of `GetAll`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chart {
    pub id: String,
    pub title: String,
    pub period: String,
    pub picture: Option<String>,
    pub intro: Option<String>,
    pub listens: Option<u64>,
    pub updated: Option<String>,
}

fn clean(text: Option<String>) -> Option<String> {
    text.map(|t| entities::decode(&t).trim().to_owned())
        .filter(|t| !t.is_empty())
}

/// The charts in `GetAll`'s answer, group by group.
pub fn read_charts(data: &Value) -> Vec<Chart> {
    list(data, "group")
        .iter()
        .flat_map(|group| list(group, "toplist"))
        .filter_map(|entry| {
            let id = text(entry, &["topId", "topid", "id"])?;
            if !id.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Some(Chart {
                title: clean(text(entry, &["title", "topTitle", "name"]))
                    .unwrap_or_else(|| format!("Chart {id}")),
                period: text(entry, &["period"]).unwrap_or_default(),
                picture: text(entry, &["frontPicUrl", "headPicUrl", "mbFrontPicUrl", "picUrl"]),
                intro: clean(text(entry, &["intro", "titleDetail"])),
                listens: number(entry, &["listenNum", "listennum"]),
                updated: text(entry, &["updateTime", "update_time"]),
                id,
            })
        })
        .collect()
}

/// The charts, read at most every ten minutes.
fn charts() -> Result<Vec<Chart>> {
    let now = clock::now_utc_ms();
    if let Some(kept) = CHARTS.with(|c| {
        c.borrow()
            .as_ref()
            .filter(|(at, _)| now.saturating_sub(*at) < CHARTS_TTL_MS)
            .map(|(_, charts)| charts.clone())
    }) {
        return Ok(kept);
    }
    let data = api::call("musicToplist.ToplistInfoServer", "GetAll", json!({}))?;
    let charts = read_charts(&data);
    CHARTS.with(|c| *c.borrow_mut() = Some((now, charts.clone())));
    Ok(charts)
}

/// `qqm:top:<id>`.
pub fn chart_id(id: &str) -> String {
    format!("qqm:top:{id}")
}

fn chart_item(chart: &Chart) -> Item {
    let mut item = Item::new(ItemKind::Playlist, chart_id(&chart.id), chart.title.clone());
    item.artist = Some("QQ Music".into());
    item.artwork = chart.picture.as_deref().and_then(api::picture);
    item
}

/// The recommended playlists.
fn recommended() -> Result<Vec<Item>> {
    let data = api::call(
        "playlist.HotRecommendServer",
        "get_hot_recommend",
        json!({ "async": 1, "cmd": 2 }),
    )?;
    Ok(list(&data, "v_hot")
        .iter()
        .filter_map(|entry| {
            let id = text(entry, &["content_id", "dissid", "tid"])?;
            if !id.bytes().all(|b| b.is_ascii_digit()) || id == "0" {
                return None;
            }
            let title =
                clean(text(entry, &["title", "dissname"])).unwrap_or_else(|| format!("Playlist {id}"));
            let mut item = Item::new(ItemKind::Playlist, items::playlist_id(&id), title);
            item.artist = clean(text(entry, &["username", "creator"]));
            let cover = text(entry, &["cover", "imgurl", "picurl"]);
            api::remember_cover(&item.id, cover.as_deref());
            item.artwork = cover.as_deref().and_then(api::picture);
            Some(item)
        })
        .collect())
}

/// The latest songs of every region (`type` 5, the web page's first tab).
fn new_songs() -> Result<Vec<Item>> {
    let data = api::call("newsong.NewSongServer", "get_new_song_info", json!({ "type": 5 }))?;
    Ok(items::tracks(&model::tracks(
        data.get("songlist").unwrap_or(&Value::Null),
    )))
}

/// The newest albums of mainland China (`area` 1, the web page's first tab).
fn new_albums() -> Result<Vec<Item>> {
    let data = api::call(
        "newalbum.NewAlbumServer",
        "get_new_album_info",
        json!({ "area": 1, "sin": 0, "num": SHELF }),
    )?;
    Ok(list(&data, "albums").iter().filter_map(items::album).collect())
}

/// The card of the daily 30 (每日30首) in the recommend feed.
const DAILY_CARD: u64 = 510;

/// The account's daily 30 playlist in `get_recommend_feed`'s answer: the id
/// of the card with subtype 510 among its shelves' niches' cards.
pub fn daily_playlist(feed: &Value) -> Option<String> {
    list(feed, "v_shelf")
        .iter()
        .flat_map(|shelf| list(shelf, "v_niche"))
        .flat_map(|niche| list(niche, "v_card"))
        .find(|card| number(card, &["subtype"]) == Some(DAILY_CARD))
        .and_then(|card| text(card, &["id"]))
        .filter(|id| id.bytes().all(|b| b.is_ascii_digit()) && id != "0")
}

/// `recommendations.for-user` (For You): the account's daily 30, the
/// playlist QQ Music makes for it every day, which the recommend feed names
/// (`music.recommend.RecommendFeed` `get_recommend_feed`, card subtype
/// 510), in QQ Music's order. The cursor is `<playlist>:<offset>`.
pub fn for_user(page: &PageRequest) -> Result<ItemPage> {
    api::require_session()?;
    let (id, offset) = match page.cursor.as_deref().filter(|c| !c.is_empty()) {
        Some(cursor) => {
            let (id, offset) = cursor
                .split_once(':')
                .filter(|(id, offset)| {
                    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && !offset.is_empty()
                })
                .ok_or_else(|| PluginError::invalid_input(format!("bad cursor {cursor:?}")))?;
            (id.to_string(), offset.to_string())
        }
        None => {
            let feed = api::call_signed_in(
                "music.recommend.RecommendFeed",
                "get_recommend_feed",
                json!({ "direction": 0, "page": 1, "v_cache": [], "v_uniq": [], "s_num": 0 }),
            )?;
            match daily_playlist(&feed) {
                Some(id) => (id, "0".to_string()),
                None => return Ok(ItemPage::new(Vec::new())),
            }
        }
    };
    let mut songs = crate::catalog::playlist_page(
        &id,
        &PageRequest {
            cursor: Some(offset),
            limit: page.limit,
        },
    )?;
    songs.next = songs.next.map(|next| format!("{id}:{next}"));
    Ok(songs)
}

/// A page of a chart's songs, for its current period.
pub fn chart_page(id: &str, page: &PageRequest) -> Result<ItemPage> {
    let chart = charts()?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or(PluginError::NotFound)?;
    let offset = paging::offset(page)?;
    let limit = paging::limit(page);
    let data = api::call(
        "musicToplist.ToplistInfoServer",
        "GetDetail",
        json!({ "topId": id.parse::<u64>().unwrap_or(0), "offset": offset, "num": limit, "period": chart.period }),
    )?;
    let songs = model::tracks(data.get("songInfoList").unwrap_or(&Value::Null));
    let total = data
        .get("data")
        .and_then(|d| number(d, &["totalNum", "total"]))
        .map(|t| t as usize);
    Ok(paging::served(items::tracks(&songs), offset, limit, total))
}

/// A See All folder of Discover, listed in full; `None` for other folders.
pub fn browse_folder(name: &str, page: &PageRequest) -> Option<Result<ItemPage>> {
    let items = match name {
        "recommended" => recommended(),
        "new_songs" => new_songs(),
        "new_albums" => new_albums(),
        "charts" => charts().map(|charts| charts.iter().map(chart_item).collect()),
        _ => return None,
    };
    Some(items.and_then(|items| paging::slice(items, page)))
}

/// The Discover page. A shelf whose list fails is left out; the sign-in,
/// the rate limit and the network fail the page.
pub fn discover() -> Result<Vec<Shelf>> {
    type Fetch = fn() -> Result<Vec<Item>>;
    let lists: [(&str, &str, ShelfStyle, Fetch); 4] = [
        (
            "recommended",
            "Recommended Playlists",
            ShelfStyle::Grid,
            recommended,
        ),
        ("new_songs", "New Songs", ShelfStyle::Row, new_songs),
        ("new_albums", "New Albums", ShelfStyle::Grid, new_albums),
        ("charts", "Charts", ShelfStyle::Grid, || {
            charts().map(|charts| charts.iter().map(chart_item).collect())
        }),
    ];
    let mut shelves = Vec::new();
    for (name, title, style, fetch) in lists {
        match fetch() {
            Ok(mut found) if !found.is_empty() => {
                found.truncate(SHELF);
                shelves.push(Shelf {
                    id: name.into(),
                    title: title.into(),
                    style,
                    items: found,
                    more: Some(items::folder(name, title).id),
                });
            }
            Ok(_) => {}
            Err(error @ (PluginError::AuthRequired | PluginError::RateLimited | PluginError::Network(_))) => {
                return Err(error);
            }
            Err(error) => jf_plugin_sdk::warn!("no {title} for Discover: {}", crate::error_text(&error)),
        }
    }
    Ok(shelves)
}

fn fact(key: FactKey, value: Option<String>) -> Option<Fact> {
    let value = clean(value)?;
    Some(Fact { key, value })
}

/// The text of one `info` entry of a song's details: its `content` values.
fn info_value(entry: &Value) -> Option<String> {
    let values: Vec<String> = list(entry, "content")
        .iter()
        .filter_map(|c| text(c, &["value", "name"]))
        .map(|v| entities::decode(&v))
        .collect();
    (!values.is_empty()).then(|| values.join(", "))
}

/// Facts and notes from the `info` list of `get_song_detail_yqq`, by the
/// entries' `type`: `lan`, `genre`, `pub_time`, `lyric` (lyricist),
/// `composer`, `company`, `intro`.
pub fn song_info(info: &[Value]) -> (Vec<Fact>, Option<String>) {
    let mut facts = Vec::new();
    let mut notes = None;
    for entry in info {
        let Some(value) = info_value(entry) else {
            continue;
        };
        let key = match text(entry, &["type"]).as_deref() {
            Some("lan") => FactKey::Language,
            Some("genre") => FactKey::Genre,
            Some("pub_time") => FactKey::Released,
            Some("lyric") => FactKey::Lyricist,
            Some("composer") => FactKey::Composer,
            Some("company") => FactKey::Label,
            Some("intro") => {
                notes = Some(value);
                continue;
            }
            _ => continue,
        };
        facts.extend(fact(key, Some(value)));
    }
    (facts, notes)
}

fn song_details(mid: &str) -> Result<ItemDetails> {
    let data = api::call(
        "music.pf_song_detail_svr",
        "get_song_detail_yqq",
        json!({ "song_type": 0, "song_mid": mid }),
    )?;
    let track = data
        .get("track_info")
        .and_then(model::track)
        .ok_or(PluginError::NotFound)?;
    let (facts, notes) = song_info(list(&data, "info"));
    Ok(ItemDetails {
        description: notes,
        image: api::album_picture(&track.album.mid, LARGE),
        facts,
        comment_count: None,
    })
}

fn album_details(mid: &str) -> Result<ItemDetails> {
    let data = api::call(
        "music.musichallAlbum.AlbumInfoServer",
        "GetAlbumDetail",
        json!({ "albumMid": mid }),
    )?;
    let basic = data.get("basicInfo").ok_or(PluginError::NotFound)?;
    let company = data.get("company").and_then(|c| text(c, &["name"]));
    Ok(ItemDetails {
        description: clean(text(basic, &["desc", "albumDesc"])),
        image: api::album_picture(mid, LARGE),
        facts: [
            fact(FactKey::Released, text(basic, &["publishDate", "pubTime"])),
            fact(FactKey::Genre, text(basic, &["genre"])),
            fact(FactKey::Language, text(basic, &["language"])),
            fact(FactKey::Other("Type".into()), text(basic, &["albumType"])),
            fact(FactKey::Label, company),
        ]
        .into_iter()
        .flatten()
        .collect(),
        comment_count: None,
    })
}

/// `1234567` as `1,234,567`.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn listens(n: Option<u64>) -> Option<Fact> {
    fact(
        FactKey::Popularity,
        n.filter(|n| *n > 0).map(|n| format!("{} listens", thousands(n))),
    )
}

fn playlist_details(id: &str) -> Result<ItemDetails> {
    let data = api::call(
        "music.srfDissInfo.aiDissInfo",
        "uniform_get_Dissinfo",
        json!({
            "disstid": id.parse::<u64>().unwrap_or(0), "userinfo": 1, "tag": 1, "orderlist": 0,
            "song_begin": 0, "song_num": 1, "onlysonglist": 0, "enc_host_uin": "",
        }),
    )?;
    let info = data.get("dirinfo").ok_or(PluginError::NotFound)?;
    let tags: Vec<String> = list(info, "tag")
        .iter()
        .filter_map(|t| text(t, &["name"]))
        .map(|t| entities::decode(&t))
        .collect();
    Ok(ItemDetails {
        description: clean(text(info, &["desc", "introduction"])),
        image: text(info, &["picurl", "picUrl", "cover"])
            .as_deref()
            .and_then(api::picture),
        facts: [
            listens(number(info, &["listennum", "listenNum"])),
            fact(FactKey::Other("Tags".into()), Some(tags.join(", "))),
        ]
        .into_iter()
        .flatten()
        .collect(),
        comment_count: None,
    })
}

/// A singer's details from `GetSingerDetail`: the biography (or the wiki
/// text), genre, other name, birthday and region.
fn singer_details(mid: &str) -> Result<ItemDetails> {
    let data = api::call(
        "music.musichallSinger.SingerInfoInter",
        "GetSingerDetail",
        json!({
            "singer_mids": [mid], "ex_singer": 1, "wiki_singer": 1, "group_singer": 0, "pic": 1,
            "photos": 0,
        }),
    )?;
    let singer = list(&data, "singer_list").first().ok_or(PluginError::NotFound)?;
    let extra = singer.get("ex_info").unwrap_or(&Value::Null);
    let description = clean(text(extra, &["desc"])).or_else(|| clean(text(singer, &["wiki"])));
    Ok(ItemDetails {
        description,
        image: api::singer_picture(mid, LARGE),
        facts: [
            fact(FactKey::Genre, text(extra, &["genre"])),
            fact(
                FactKey::Other("Also Known As".into()),
                text(extra, &["foreign_name"]),
            ),
            fact(FactKey::Other("Born".into()), text(extra, &["birthday"])),
            fact(FactKey::Other("Region".into()), text(extra, &["area"])),
        ]
        .into_iter()
        .flatten()
        .collect(),
        comment_count: None,
    })
}

fn chart_details(id: &str) -> Result<ItemDetails> {
    let chart = charts()?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or(PluginError::NotFound)?;
    Ok(ItemDetails {
        description: chart.intro.clone(),
        image: chart.picture.as_deref().and_then(api::picture),
        facts: [
            listens(chart.listens),
            fact(FactKey::Other("Updated".into()), chart.updated.clone()),
        ]
        .into_iter()
        .flatten()
        .collect(),
        comment_count: None,
    })
}

/// Details of one of the plugin's items.
pub fn details(item: &Item) -> Result<ItemDetails> {
    if let Some(chart) = item.id.strip_prefix("qqm:top:") {
        return chart_details(chart);
    }
    match Id::parse(&item.id) {
        Some(Id::Track(mid)) => song_details(mid),
        Some(Id::Album(mid)) => album_details(mid),
        Some(Id::Playlist(id)) => playlist_details(id),
        Some(Id::Artist(mid)) => singer_details(mid),
        // Folders have nothing to say.
        Some(Id::Folder(_)) => Err(PluginError::Unsupported),
        None => Err(PluginError::NotFound),
    }
}

/// Avatars next to comments.
const AVATAR: u32 = 100;
/// Most comments asked for at once (the web player asks for 25).
const COMMENTS_MAX: usize = 25;

/// Where an item's comments are: QQ Music's kind of thread and the item's
/// numeric id (songs 1, albums 2, charts 4).
fn thread(item: &Item) -> Result<(u32, u64)> {
    if let Some(chart) = chart_of(&item.id) {
        return Ok((4, chart.parse().map_err(|_| PluginError::NotFound)?));
    }
    match Id::parse(&item.id) {
        Some(Id::Track(mid)) => match crate::catalog::song(mid)?.id {
            0 => Err(PluginError::NotFound),
            id => Ok((1, id)),
        },
        Some(Id::Album(mid)) => {
            let data = api::call(
                "music.musichallAlbum.AlbumInfoServer",
                "GetAlbumDetail",
                json!({ "albumMid": mid }),
            )?;
            let id = data
                .get("basicInfo")
                .and_then(|b| number(b, &["albumID", "albumId", "id"]))
                .filter(|id| *id > 0)
                .ok_or(PluginError::NotFound)?;
            Ok((2, id))
        }
        // Playlists' and singers' threads could not be checked.
        Some(Id::Playlist(_) | Id::Artist(_) | Id::Folder(_)) => Err(PluginError::Unsupported),
        None => Err(PluginError::NotFound),
    }
}

/// A comment's text: QQ Music's emoji codes (`[em]e400846[/em]`) left out,
/// written line breaks (`\n`) made real ones.
pub fn comment_text(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(start) = rest.find("[em]") {
        out.push_str(&rest[..start]);
        match rest[start..].find("[/em]") {
            Some(end) => rest = &rest[start + end + "[/em]".len()..],
            None => {
                rest = &rest[start..];
                break;
            }
        }
    }
    out.push_str(rest);
    entities::decode(&out.replace("\\n", "\n")).trim().to_string()
}

fn comment(entry: &Value) -> Option<Comment> {
    let id = text(entry, &["CmId", "cmid"])?;
    let words = comment_text(&text(entry, &["Content", "content"])?);
    if words.is_empty() {
        return None;
    }
    Some(Comment {
        id,
        author: clean(text(entry, &["Nick", "nick"])).unwrap_or_else(|| "QQ Music user".into()),
        avatar: text(entry, &["Avatar", "avatarurl"])
            .as_deref()
            .and_then(api::picture)
            .map(|mut image| {
                image.width = Some(AVATAR);
                image.height = Some(AVATAR);
                image
            }),
        text: words,
        likes: number(entry, &["PraiseNum", "praisenum"]),
        time_ms: number(entry, &["PubTime", "time"]).map(|s| s.saturating_mul(1000)),
        replies: number(entry, &["SubCommentCnt", "ReplyCnt", "ReplyNum"]),
    })
}

/// The comments of one `CommentRead` answer, whether it has more, and the
/// last one's sequence number (where the next page starts).
fn comment_list(data: &Value) -> (Vec<Comment>, bool, Option<String>) {
    let list = data.get("CommentList").unwrap_or(&Value::Null);
    let entries = model::list(list, "Comments");
    let last = entries.last().and_then(|c| text(c, &["SeqNo"]));
    let more = list
        .get("HasMore")
        .is_some_and(|m| m.as_bool().unwrap_or(m.as_u64().is_some_and(|n| n > 0)));
    (entries.iter().filter_map(comment).collect(), more, last)
}

/// A page of comments on a song, album or chart: the hot ones with the first
/// page, then the latest. The cursor is `<page>:<last sequence number>`.
pub fn comments(item: &Item, page: &PageRequest) -> Result<CommentPage> {
    let (kind, id) = thread(item)?;
    let (page_number, last) = match page.cursor.as_deref().filter(|c| !c.is_empty()) {
        None => (0u32, String::new()),
        Some(cursor) => {
            let (n, seq) = cursor
                .split_once(':')
                .ok_or_else(|| PluginError::invalid_input(format!("bad cursor {cursor:?}")))?;
            let n = n
                .parse::<u32>()
                .map_err(|_| PluginError::invalid_input(format!("bad cursor {cursor:?}")))?;
            (n, seq.to_string())
        }
    };
    let size = paging::limit(page).min(COMMENTS_MAX);
    let biz_id = id.to_string();
    let data = api::call(
        "music.globalComment.CommentRead",
        "GetNewCommentList",
        json!({
            "BizType": kind, "BizId": biz_id, "LastCommentSeqNo": last, "PageSize": size,
            "PageNum": page_number, "FromCommentId": "", "WithHot": 1, "PicEnable": 1, "LastTotal": 0,
            "LastTotalVer": "0",
        }),
    )?;
    let (latest, more, last) = comment_list(&data);
    let hot = if page_number == 0 {
        let hot_type = if kind == 1 { 1 } else { 2 };
        match api::call(
            "music.globalComment.CommentRead",
            "GetHotCommentList",
            json!({
                "BizType": kind, "BizId": biz_id, "LastCommentSeqNo": "", "PageSize": 15,
                "PageNum": 0, "HotType": hot_type, "WithAirborne": 0, "PicEnable": 1,
            }),
        ) {
            Ok(hot) => comment_list(&hot).0,
            Err(error @ (PluginError::AuthRequired | PluginError::RateLimited | PluginError::Network(_))) => {
                return Err(error);
            }
            Err(error) => {
                jf_plugin_sdk::warn!("no hot comments: {}", crate::error_text(&error));
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };
    let total = number(&data, &["TotalCmNum", "Total"])
        .or_else(|| data.get("CommentList").and_then(|l| number(l, &["Total"])));
    Ok(CommentPage {
        hot,
        next: match (more, last) {
            (true, Some(seq)) if !latest.is_empty() => Some(format!("{}:{seq}", page_number + 1)),
            _ => None,
        },
        comments: latest,
        total,
    })
}

/// Whether `id` is one of the plugin's charts; browse lists its songs.
pub fn chart_of(id: &str) -> Option<&str> {
    id.strip_prefix("qqm:top:")
        .filter(|n| !n.is_empty() && n.len() <= 12 && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charts_come_group_by_group() {
        let data = json!({ "group": [
            { "groupId": 0, "groupName": "Mock group", "toplist": [
                { "topId": 62, "title": "Mock Soaring", "period": "2026-11-19", "frontPicUrl": "http://y.gtimg.cn/music/c.jpg",
                  "intro": "Invented &amp; climbing", "listenNum": 1234, "updateTime": "2026-11-19" },
                { "topId": "x", "title": "Not a chart" }
            ] },
            { "toplist": [ { "topId": 26, "title": "Mock Hot", "period": "2026_46" } ] }
        ] });
        let charts = read_charts(&data);
        let ids: Vec<&str> = charts.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["62", "26"]);
        assert_eq!(charts[0].intro.as_deref(), Some("Invented & climbing"));
        assert_eq!(
            (charts[0].listens, charts[1].period.as_str()),
            (Some(1234), "2026_46")
        );
        assert_eq!(chart_of("qqm:top:62"), Some("62"));
        assert_eq!(chart_of("qqm:top:../x"), None);
    }

    #[test]
    fn finds_the_daily_30() {
        let feed = json!({ "v_shelf": [
            { "v_niche": [ { "v_card": [ { "type": 200, "subtype": 0, "id": 9301 } ] } ] },
            { "v_niche": [ { "v_card": [
                { "type": 500, "subtype": 0, "jumptype": 10014, "id": 8100001 },
                { "type": 500, "subtype": 510, "jumptype": 10014, "id": "8000010", "title": "每日30首" }
            ] } ] }
        ] });
        assert_eq!(daily_playlist(&feed).as_deref(), Some("8000010"));
        assert_eq!(daily_playlist(&json!({ "v_shelf": [] })), None);
        let odd =
            json!({ "v_shelf": [ { "v_niche": [ { "v_card": [ { "subtype": 510, "id": "x1" } ] } ] } ] });
        assert_eq!(daily_playlist(&odd), None);
    }

    #[test]
    fn comments_read_leniently() {
        assert_eq!(
            comment_text("Nice[em]e400846[/em] song\\nline two"),
            "Nice song\nline two"
        );
        assert_eq!(comment_text("[em]e1[/em]"), "");
        assert_eq!(comment_text("open [em]tag"), "open [em]tag");
        let data = json!({ "TotalCmNum": 7, "CommentList": { "HasMore": 1, "Comments": [
            { "CmId": "c1", "SeqNo": "s1", "Nick": "Mock &amp; Listener", "Content": "Lovely", "PraiseNum": 12,
              "PubTime": 1_700_000_000, "Avatar": "https://y.gtimg.cn/music/a.jpg" },
            { "CmId": "c2", "SeqNo": "s2", "Content": "[em]e1[/em]" },
            { "SeqNo": "s3", "Content": "no id" }
        ] } });
        let (list, more, last) = comment_list(&data);
        assert!(more);
        assert_eq!(last.as_deref(), Some("s3"));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].author, "Mock & Listener");
        assert_eq!(
            (list[0].likes, list[0].time_ms),
            (Some(12), Some(1_700_000_000_000))
        );
        assert!(list[0].avatar.is_some());
    }

    #[test]
    fn song_info_by_type() {
        let info = vec![
            json!({ "type": "lan", "title": "语种", "content": [{ "value": "国语" }] }),
            json!({ "type": "genre", "content": [{ "value": "Pop" }, { "value": "Folk" }] }),
            json!({ "type": "pub_time", "content": [{ "value": "2021-03-05" }] }),
            json!({ "type": "lyric", "content": [{ "value": "Mock Writer" }] }),
            json!({ "type": "composer", "content": [{ "value": "Mock Composer" }] }),
            json!({ "type": "intro", "content": [{ "value": "Invented notes &amp; more." }] }),
            json!({ "type": "unknown", "content": [{ "value": "ignored" }] }),
            json!({ "type": "company", "content": [] }),
        ];
        let (facts, notes) = song_info(&info);
        let facts: Vec<(FactKey, String)> = facts.into_iter().map(|f| (f.key, f.value)).collect();
        assert_eq!(
            facts,
            [
                (FactKey::Language, "国语".to_string()),
                (FactKey::Genre, "Pop, Folk".into()),
                (FactKey::Released, "2021-03-05".into()),
                (FactKey::Lyricist, "Mock Writer".into()),
                (FactKey::Composer, "Mock Composer".into()),
            ]
        );
        assert_eq!(notes.as_deref(), Some("Invented notes & more."));
    }
}
