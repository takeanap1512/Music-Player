use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub channel: String,
}

pub fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap_or_default()
}

#[derive(Deserialize)]
struct OEmbed {
    title: String,
    author_name: String,
}

/// Title and channel of a pasted video, via the public oEmbed endpoint (no API key).
pub async fn video_info(client: &reqwest::Client, id: &str) -> Result<Track, String> {
    if !is_video_id(id) {
        return Err("Mã video không hợp lệ".into());
    }
    let watch = format!("https://www.youtube.com/watch?v={id}");
    let response = client
        .get("https://www.youtube.com/oembed")
        .query(&[("format", "json"), ("url", watch.as_str())])
        .send()
        .await
        .map_err(|_| "Không kết nối được YouTube".to_string())?;
    if !response.status().is_success() {
        return Err("Không lấy được thông tin video".into());
    }
    let info: OEmbed = response
        .json()
        .await
        .map_err(|_| "YouTube trả về dữ liệu lạ".to_string())?;
    Ok(Track {
        id: id.to_string(),
        title: info.title,
        channel: info.author_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_video_ids() {
        assert!(is_video_id("dQw4w9WgXcQ"));
        assert!(!is_video_id("short"));
        assert!(!is_video_id("dQw4w9WgXc&"));
    }
}
