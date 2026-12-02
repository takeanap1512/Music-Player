use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub channel: String,
    /// Cover address. Empty for YouTube, whose thumbnail follows from the id.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub art: String,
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
        art: String::new(),
    })
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    items: Vec<SearchItem>,
}

#[derive(Deserialize)]
struct SearchItem {
    id: SearchId,
    snippet: Snippet,
}

#[derive(Deserialize)]
struct SearchId {
    #[serde(rename = "videoId")]
    video_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snippet {
    title: String,
    channel_title: String,
}

/// Searches embeddable videos with the YouTube Data API v3 (100 quota units per call).
pub async fn search(
    client: &reqwest::Client,
    api_key: &str,
    query: &str,
) -> Result<Vec<Track>, String> {
    if api_key.is_empty() {
        return Err("Chưa có API key. Thêm key ở mục Cài đặt.".into());
    }
    let response = client
        .get("https://www.googleapis.com/youtube/v3/search")
        // The key goes in a header so that it never shows up in URLs or logs.
        .header("X-goog-api-key", api_key)
        .query(&[
            ("part", "snippet"),
            ("type", "video"),
            ("videoEmbeddable", "true"),
            ("maxResults", "20"),
            ("q", query),
        ])
        .send()
        .await
        .map_err(|_| "Không kết nối được YouTube".to_string())?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|_| "Mất kết nối khi đang tải kết quả".to_string())?;
    if status != 200 {
        return Err(api_error(status, &body));
    }
    parse_search(&body)
}

fn parse_search(body: &str) -> Result<Vec<Track>, String> {
    let response: SearchResponse =
        serde_json::from_str(body).map_err(|_| "YouTube trả về dữ liệu lạ".to_string())?;
    Ok(response
        .items
        .into_iter()
        .filter_map(|item| {
            let id = item.id.video_id.filter(|id| is_video_id(id))?;
            Some(Track {
                id,
                title: unescape(&item.snippet.title),
                channel: unescape(&item.snippet.channel_title),
                art: String::new(),
            })
        })
        .collect())
}

fn api_error(status: u16, body: &str) -> String {
    if body.contains("quotaExceeded") || body.contains("rateLimitExceeded") {
        "Đã hết quota tìm kiếm hôm nay. Quota được đặt lại lúc nửa đêm giờ Thái Bình Dương.".into()
    } else if body.contains("API_KEY_INVALID") || body.contains("API key not valid") {
        "API key không hợp lệ. Kiểm tra lại ở mục Cài đặt.".into()
    } else if body.contains("accessNotConfigured") || body.contains("SERVICE_DISABLED") {
        "Project của key chưa bật YouTube Data API v3.".into()
    } else {
        format!("YouTube từ chối yêu cầu (mã {status})")
    }
}

/// The search endpoint returns HTML-escaped text.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest.find(';').and_then(|end| {
            let value = match &rest[1..end] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                entity => {
                    let number = entity.strip_prefix('#')?;
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((value, end + 1))
        });
        let (value, used) = decoded.unwrap_or(('&', 1));
        out.push(value);
        rest = &rest[used..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_results() {
        let body = r#"{"items":[
            {"id":{"videoId":"dQw4w9WgXcQ"},"snippet":{"title":"Rock &amp; Roll &#39;99","channelTitle":"A &quot;B&quot;"}},
            {"id":{"channelId":"UC123"},"snippet":{"title":"channel","channelTitle":"x"}}
        ]}"#;
        assert_eq!(
            parse_search(body).unwrap(),
            vec![Track {
                id: "dQw4w9WgXcQ".into(),
                title: "Rock & Roll '99".into(),
                channel: "A \"B\"".into(),
                art: String::new(),
            }]
        );
        assert!(parse_search("{}").unwrap().is_empty());
        assert!(parse_search("<html>").is_err());
    }

    #[test]
    fn unescapes_without_breaking_plain_text() {
        assert_eq!(
            unescape("Tom & Jerry; &#x41; &bogus; &"),
            "Tom & Jerry; A &bogus; &"
        );
        assert_eq!(unescape("Nhạc Việt &amp; US"), "Nhạc Việt & US");
    }

    #[test]
    fn explains_api_errors() {
        let quota = r#"{"error":{"errors":[{"reason":"quotaExceeded"}]}}"#;
        assert!(api_error(403, quota).contains("quota"));
        let key = r#"{"error":{"details":[{"reason":"API_KEY_INVALID"}]}}"#;
        assert!(api_error(400, key).contains("không hợp lệ"));
        assert!(api_error(500, "").contains("500"));
    }

    #[test]
    fn validates_video_ids() {
        assert!(is_video_id("dQw4w9WgXcQ"));
        assert!(!is_video_id("short"));
        assert!(!is_video_id("dQw4w9WgXc&"));
    }
}
