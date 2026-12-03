use crate::links::is_video_id;
use crate::settings::Track;
use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

pub fn client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36")
        .build()
        .unwrap_or_default()
}

pub fn thumbnail_url(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")
}

#[derive(Deserialize)]
struct OEmbed {
    title: String,
    author_name: String,
}

pub async fn video_info(client: &Client, id: &str) -> Result<Track, String> {
    if !is_video_id(id) {
        return Err("Mã video không hợp lệ".into());
    }
    let watch = format!("https://www.youtube.com/watch?v={id}");
    let resp = client
        .get("https://www.youtube.com/oembed")
        .query(&[("format", "json"), ("url", watch.as_str())])
        .send()
        .await
        .map_err(|_| "Không kết nối được YouTube".to_string())?;
    if !resp.status().is_success() {
        return Err("Không lấy được thông tin video".into());
    }
    let info: OEmbed = resp
        .json()
        .await
        .map_err(|_| "YouTube trả về dữ liệu lạ".to_string())?;
    Ok(Track {
        id: id.to_string(),
        title: info.title,
        channel: info.author_name,
        art: thumbnail_url(id),
    })
}

fn web_remix_context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20250310.01.00",
            "hl": "vi",
            "gl": "VN"
        }
    })
}

/// Searches YouTube Music via Innertube (no API key required).
pub async fn search(client: &Client, query: &str) -> Result<Vec<Track>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let body = json!({
        "context": web_remix_context(),
        "query": query,
        "params": "EgWKAQIIAWoMEAMQBBAJEAoQBRAV"
    });

    let resp = client
        .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Lỗi kết nối tìm kiếm YouTube Music: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("YouTube Music từ chối tìm kiếm (HTTP {})", resp.status()));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|_| "YouTube Music trả về JSON không hợp lệ".to_string())?;

    let mut tracks = Vec::new();
    collect_ytm_items(&val, &mut tracks);
    if tracks.is_empty() {
        // Retry without song-only filter in case the query only matches videos
        let fallback_body = json!({
            "context": web_remix_context(),
            "query": query
        });
        if let Ok(r) = client
            .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
            .header("Origin", "https://music.youtube.com")
            .json(&fallback_body)
            .send()
            .await
        {
            if let Ok(v) = r.json::<Value>().await {
                collect_ytm_items(&v, &mut tracks);
            }
        }
    }
    Ok(tracks)
}

/// Fetches tracks from a YouTube / YouTube Music playlist or Mix (`RD...`).
pub async fn playlist_tracks(client: &Client, list_id: &str) -> Result<Vec<Track>, String> {
    let mut tracks = Vec::new();
    if list_id.starts_with("RD") {
        let body = json!({
            "context": web_remix_context(),
            "playlistId": list_id,
            "isAudioOnly": true
        });
        let resp = client
            .post("https://music.youtube.com/youtubei/v1/next?prettyPrint=false")
            .header("Origin", "https://music.youtube.com")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Không đọc được Mix: {e}"))?;
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<Value>().await {
                collect_playlist_panel_items(&val, &mut tracks);
            }
        }
    }

    if tracks.is_empty() {
        let browse_id = if list_id.starts_with("VL") {
            list_id.to_string()
        } else {
            format!("VL{list_id}")
        };
        let body = json!({
            "context": web_remix_context(),
            "browseId": browse_id
        });
        let resp = client
            .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
            .header("Origin", "https://music.youtube.com")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Không đọc được playlist: {e}"))?;
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<Value>().await {
                collect_ytm_items(&val, &mut tracks);
            }
        }
    }

    if tracks.is_empty() {
        return Err("Không đọc được danh sách bài (playlist có thể ở chế độ riêng tư).".into());
    }
    Ok(tracks)
}

#[derive(Debug, Clone)]
pub struct AudioStream {
    pub url: String,
    #[allow(dead_code)]
    pub mime: String,
    pub user_agent: Option<String>,
}

/// Resolves a direct audio-only stream URL for a YouTube video ID.
pub async fn resolve_audio_stream(client: &Client, video_id: &str) -> Result<AudioStream, String> {
    let clients: [(&str, Value); 3] = [
        (
            "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; Quest 3 Build/SQ3A.220605.009.A1) gzip",
            json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.60.19",
                "deviceMake": "Oculus",
                "deviceModel": "Quest 3",
                "osName": "Android",
                "osVersion": "12L",
                "hl": "en",
                "gl": "US"
            }),
        ),
        (
            "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            json!({
                "clientName": "IOS",
                "clientVersion": "20.10.4",
                "deviceMake": "Apple",
                "deviceModel": "iPhone16,2",
                "osName": "iPhone",
                "osVersion": "18.3.2.22D82",
                "hl": "en",
                "gl": "US"
            }),
        ),
        (
            "com.google.android.apps.youtube.music/7.29.52 (Linux; U; Android 14) gzip",
            json!({
                "clientName": "ANDROID_MUSIC",
                "clientVersion": "7.29.52",
                "androidSdkVersion": 34,
                "osName": "Android",
                "osVersion": "14",
                "hl": "en",
                "gl": "US"
            }),
        ),
    ];

    let mut last_err = String::from("Không lấy được luồng âm thanh");
    for (ua, client_ctx) in clients {
        let body = json!({
            "context": { "client": client_ctx },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });
        let Ok(resp) = client
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", ua)
            .json(&body)
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            last_err = format!("YouTube trả về HTTP {}", resp.status());
            continue;
        }
        let Ok(val) = resp.json::<Value>().await else {
            continue;
        };

        if let Some(mut stream) = pick_best_audio_format(&val) {
            stream.user_agent = Some(ua.to_string());
            return Ok(stream);
        }
        if let Some(reason) = val
            .pointer("/playabilityStatus/reason")
            .and_then(|v| v.as_str())
        {
            last_err = reason.to_string();
        }
    }

    Err(last_err)
}

fn pick_best_audio_format(val: &Value) -> Option<AudioStream> {
    let formats = val
        .pointer("/streamingData/adaptiveFormats")
        .and_then(|v| v.as_array())?;

    // Prefer audio/mp4 (AAC, plays cleanly in symphonia/rodio) or audio/webm
    let mut best: Option<(u64, AudioStream)> = None;
    for fmt in formats {
        let mime = fmt.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
        if !mime.starts_with("audio/") {
            continue;
        }
        let Some(url) = fmt.get("url").and_then(|v| v.as_str()) else {
            continue;
        };
        let bitrate = fmt.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0);
        let is_mp4 = mime.starts_with("audio/mp4");
        let score = bitrate + if is_mp4 { 1_000_000 } else { 0 };
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((
                score,
                AudioStream {
                    url: url.to_string(),
                    mime: mime.to_string(),
                    user_agent: None,
                },
            ));
        }
    }
    best.map(|(_, s)| s)
}

fn runs_text(val: Option<&Value>) -> String {
    val.and_then(|v| v.get("runs"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                .collect::<String>()
        })
        .unwrap_or_default()
}

fn collect_ytm_items(val: &Value, out: &mut Vec<Track>) {
    match val {
        Value::Object(map) => {
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(track) = parse_responsive_item(renderer) {
                    if !out.iter().any(|t| t.id == track.id) {
                        out.push(track);
                    }
                }
            }
            for v in map.values() {
                collect_ytm_items(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_ytm_items(v, out);
            }
        }
        _ => {}
    }
}

fn parse_responsive_item(renderer: &Value) -> Option<Track> {
    let video_id = renderer
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            renderer.pointer(
                "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId",
            )
        })
        .and_then(|v| v.as_str())
        .filter(|id| is_video_id(id))?
        .to_string();

    let cols = renderer.get("flexColumns").and_then(|v| v.as_array())?;
    let title = cols
        .first()
        .map(|c| {
            runs_text(c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        })
        .unwrap_or_default();
    if title.is_empty() {
        return None;
    }

    let channel_raw = cols
        .get(1)
        .map(|c| {
            runs_text(c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        })
        .unwrap_or_default();
    let channel = channel_raw
        .split(" • ")
        .next()
        .unwrap_or(&channel_raw)
        .trim()
        .to_string();

    let art = renderer
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| thumbnail_url(&video_id));

    Some(Track {
        id: video_id,
        title,
        channel,
        art,
    })
}

fn collect_playlist_panel_items(val: &Value, out: &mut Vec<Track>) {
    match val {
        Value::Object(map) => {
            if let Some(renderer) = map.get("playlistPanelVideoRenderer") {
                if let Some(id) = renderer
                    .get("videoId")
                    .and_then(|v| v.as_str())
                    .filter(|id| is_video_id(id))
                {
                    let title = runs_text(renderer.get("title"));
                    let channel = runs_text(renderer.get("shortBylineText"));
                    let art = renderer
                        .pointer("/thumbnail/thumbnails")
                        .and_then(|v| v.as_array())
                        .and_then(|arr| arr.last())
                        .and_then(|t| t.get("url"))
                        .and_then(|u| u.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| thumbnail_url(id));
                    if !title.is_empty() && !out.iter().any(|t| t.id == id) {
                        out.push(Track {
                            id: id.to_string(),
                            title,
                            channel,
                            art,
                        });
                    }
                }
            }
            for v in map.values() {
                collect_playlist_panel_items(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_playlist_panel_items(v, out);
            }
        }
        _ => {}
    }
}
