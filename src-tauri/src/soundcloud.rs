//! SoundCloud metadata from public endpoints that need no credentials.
//! Playback itself happens in SoundCloud's embedded widget on the page.

use crate::youtube::Track;
use serde::Deserialize;

const SITE: &str = "https://soundcloud.com/";
const API_TRACK: &str = "https://api.soundcloud.com/tracks/";
const SHORT: &str = "https://on.soundcloud.com/";

/// A queue entry is identified by a soundcloud.com permalink, or by the API address
/// of a track when a set only reveals its number.
pub fn is_track_url(url: &str) -> bool {
    let rest = url.strip_prefix(SITE).or_else(|| url.strip_prefix(API_TRACK));
    rest.is_some_and(|rest| {
        !rest.is_empty()
            && url.len() <= 300
            && url.bytes().all(|b| b.is_ascii_graphic() && b != b'"')
    })
}

#[derive(Deserialize)]
struct OEmbed {
    title: String,
    author_name: String,
    #[serde(default)]
    thumbnail_url: Option<String>,
}

fn to_track(url: &str, info: OEmbed) -> Track {
    // oEmbed titles read "Name by Artist"; the artist already has its own line.
    let suffix = format!(" by {}", info.author_name);
    let title = info
        .title
        .strip_suffix(&suffix)
        .unwrap_or(&info.title)
        .to_string();
    Track {
        id: url.to_string(),
        title,
        channel: info.author_name,
        art: info.thumbnail_url.unwrap_or_default(),
    }
}

pub async fn track_info(client: &reqwest::Client, url: &str) -> Result<Track, String> {
    if !is_track_url(url) {
        return Err("Link SoundCloud không hợp lệ".into());
    }
    let response = client
        .get("https://soundcloud.com/oembed")
        .query(&[("format", "json"), ("url", url)])
        .send()
        .await
        .map_err(|_| "Không kết nối được SoundCloud".to_string())?;
    if !response.status().is_success() {
        return Err("Không lấy được thông tin bài".into());
    }
    let info: OEmbed = response
        .json()
        .await
        .map_err(|_| "SoundCloud trả về dữ liệu lạ".to_string())?;
    Ok(to_track(url, info))
}

/// Follows an on.soundcloud.com share link to the page it points at.
pub async fn resolve_short(client: &reqwest::Client, url: &str) -> Result<String, String> {
    if !url.starts_with(SHORT) {
        return Err("Link SoundCloud không hợp lệ".into());
    }
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|_| "Không kết nối được SoundCloud".to_string())?;
    let mut target = response.url().clone();
    target.set_query(None);
    target.set_fragment(None);
    let target = target.to_string();
    if target.starts_with(SITE) && is_track_url(&target) {
        Ok(target)
    } else {
        Err("Link rút gọn không dẫn tới bài hay playlist SoundCloud".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_soundcloud_addresses() {
        assert!(is_track_url("https://soundcloud.com/forss/flickermood"));
        assert!(is_track_url("https://api.soundcloud.com/tracks/293"));
        assert!(!is_track_url("https://soundcloud.com/"));
        assert!(!is_track_url("http://soundcloud.com/forss/flickermood"));
        assert!(!is_track_url("https://soundcloud.com.evil.test/a/b"));
        assert!(!is_track_url("https://soundcloud.com/a b"));
        assert!(!is_track_url("dQw4w9WgXcQ"));
    }

    #[test]
    fn strips_the_artist_from_the_title() {
        let info: OEmbed = serde_json::from_str(
            r#"{"title":"Flickermood by Forss","author_name":"Forss","thumbnail_url":"https://i1.sndcdn.com/a.jpg"}"#,
        )
        .unwrap();
        let track = to_track("https://soundcloud.com/forss/flickermood", info);
        assert_eq!(track.title, "Flickermood");
        assert_eq!(track.channel, "Forss");
        assert_eq!(track.art, "https://i1.sndcdn.com/a.jpg");
    }
}
