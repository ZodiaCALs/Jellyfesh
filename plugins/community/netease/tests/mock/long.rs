//! A long list for the mock: invented songs in the shape the web player's lists have, with the
//! fields a real entry also carries, so that a page of them weighs what a page of real ones does.

use serde_json::{Value, json};

/// The playlist that holds the long songs, in order.
pub const LIST: u64 = 3900;
/// The id of the first long song; the others follow it.
pub const FIRST: u64 = 2_000_000;

/// The fields of a song that no part of Jellyfesh reads.
const SONG: &str = r#"{
    "pst": 0, "t": 0, "alia": [], "pop": 95.0, "st": 0, "rt": "", "fee": 8, "v": 42, "crbt": null, "cf": "",
    "h": { "br": 320000, "fid": 0, "size": 8000000, "vd": -5432, "sr": 44100 },
    "m": { "br": 192000, "fid": 0, "size": 4800000, "vd": -5432, "sr": 44100 },
    "l": { "br": 128000, "fid": 0, "size": 3200000, "vd": -5432, "sr": 44100 },
    "sq": { "br": 999000, "fid": 0, "size": 24975000, "vd": -5432, "sr": 44100 },
    "hr": null, "a": null, "cd": "01", "rtUrl": null, "ftype": 0, "rtUrls": [], "djId": 0, "copyright": 1, "s_id": 0,
    "mark": 270336, "originCoverType": 1, "originSongSimpleData": null, "tagPicList": null, "resourceState": true,
    "version": 42, "songJumpInfo": null, "entertainmentTags": null, "awardTags": null, "single": 0,
    "noCopyrightRcmd": null, "rtype": 0, "rurl": null, "mst": 9, "cp": 7001, "mv": 0, "publishTime": 1577808000000
}"#;

/// The same for a song's privilege.
const PRIVILEGE: &str = r#"{
    "payed": 0, "realPayed": 0, "st": 0, "dl": 0, "sp": 7, "cp": 1, "subp": 1, "cs": false, "maxbr": 999000,
    "fl": 320000, "pc": null, "toast": false, "flag": 260, "paidBigBang": false, "preSell": false,
    "playMaxbr": 999000, "downloadMaxbr": 999000, "maxBrLevel": "lossless", "playMaxBrLevel": "lossless",
    "downloadMaxBrLevel": "lossless", "plLevel": "exhigh", "dlLevel": "none", "flLevel": "exhigh", "rscl": null,
    "freeTrialPrivilege": {
        "resConsumable": false, "userConsumable": false, "listenType": null, "cannotListenReason": null,
        "playReason": null, "freeLimitTagType": null
    },
    "rightSource": 0,
    "chargeInfoList": [
        { "rate": 128000, "chargeUrl": null, "chargeMessage": null, "chargeType": 0 },
        { "rate": 192000, "chargeUrl": null, "chargeMessage": null, "chargeType": 0 },
        { "rate": 320000, "chargeUrl": null, "chargeMessage": null, "chargeType": 0 },
        { "rate": 999000, "chargeUrl": null, "chargeMessage": null, "chargeType": 1 }
    ],
    "code": 0, "message": null
}"#;

/// The ids of a long list of `count` songs.
pub fn ids(count: usize) -> Vec<u64> {
    (FIRST..FIRST + count as u64).collect()
}

/// A long song, with its privilege inside (the mock takes it out where the service does).
fn song(id: u64) -> Value {
    let n = id - FIRST;
    let album = n / 12;
    let picture = 109_951_160_000_000_000 + album;
    let mut song: Value = serde_json::from_str(SONG).unwrap();
    song["id"] = json!(id);
    song["name"] = json!(format!("Mock Long Song {n}"));
    song["ar"] = json!([
        { "id": 501, "name": "Mock Artist", "tns": [], "alias": [] },
        { "id": 502, "name": "Guest Mock", "tns": [], "alias": [] }
    ]);
    song["al"] = json!({
        "id": 10_000 + album, "name": format!("Mock Long Album {album}"),
        "picUrl": format!("http://p1.music.126.net/mock-long-{album}==/{picture}.jpg"),
        "tns": [], "pic_str": picture.to_string(), "pic": picture
    });
    song["dt"] = json!(200_000 + n);
    song["no"] = json!(n % 12 + 1);
    song["privilege"] = privilege(id);
    song["stream"] = json!({ "kind": "full", "maxbr": 999_000, "type": "flac" });
    song
}

/// What the account may do with a long song: every fiftieth needs VIP.
fn privilege(id: u64) -> Value {
    let vip = (id - FIRST) % 50 == 49;
    let mut privilege: Value = serde_json::from_str(PRIVILEGE).unwrap();
    privilege["id"] = json!(id);
    privilege["fee"] = json!(if vip { 1 } else { 8 });
    privilege["pl"] = json!(if vip { 0 } else { 320_000 });
    privilege
}

/// Adds `count` long songs to the library: the playlist [`LIST`], and the liked songs in place
/// of the few it had.
pub fn add(library: &mut Value, count: usize) {
    let ids = ids(count);
    let songs = library["songs"].as_array_mut().unwrap();
    songs.extend(ids.iter().map(|id| song(*id)));
    library["liked"] = json!(ids);
    let lists = library["playlists"].as_array_mut().unwrap();
    lists[0]["trackIds"] = json!(ids);
    lists.push(json!({
        "id": LIST, "name": "Mock Long List", "userId": 90_001, "specialType": 0, "subscribed": false,
        "creator": { "userId": 90_001, "nickname": "Mock Listener" },
        "coverImgUrl": "http://p4.music.126.net/mock/playlist-3900.jpg", "trackIds": ids,
        "trackUpdateTime": 1_766_000_000_000_u64, "description": "Invented songs, many of them."
    }));
}
