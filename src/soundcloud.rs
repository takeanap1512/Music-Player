use crate::links::is_soundcloud_track_url;
use crate::settings::Track;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Mutex;

static CLIENT_ID: Mutex<Option<String>> = Mutex::new(None);

#[derive(Deserialize)]
struct OEmbed {
    title: String,
    author_name: String,
    #[serde(default)]
    thumbnail_url: Option<String>,
}

pub async fn track_info(client: &Client, url: &str) -> Result<Track, String> {
    if !is_soundcloud_track_url(url) {
        return Err("Link SoundCloud không hợp lệ".into());
    }
    let resp = client
        .get("https://soundcloud.com/oembed")
        .query(&[("format", "json"), ("url", url)])
        .send()
        .await
        .map_err(|_| "Không kết nối được SoundCloud".to_string())?;
    if !resp.status().is_success() {
        return Err("Không lấy được thông tin bài SoundCloud".into());
    }
    let info: OEmbed = resp
        .json()
        .await
        .map_err(|_| "SoundCloud trả về dữ liệu lạ".to_string())?;
    let suffix = format!(" by {}", info.author_name);
    let title = info
        .title
        .strip_suffix(&suffix)
        .unwrap_or(&info.title)
        .to_string();
    Ok(Track {
        id: url.to_string(),
        title,
        channel: info.author_name,
        art: info.thumbnail_url.unwrap_or_default(),
    })
}

pub async fn resolve_short(client: &Client, url: &str) -> Result<String, String> {
    if !url.starts_with("https://on.soundcloud.com/") {
        return Err("Link SoundCloud không hợp lệ".into());
    }
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|_| "Không kết nối được SoundCloud".to_string())?;
    let mut target = resp.url().clone();
    target.set_query(None);
    target.set_fragment(None);
    let s = target.to_string();
    if s.starts_with("https://soundcloud.com/") {
        Ok(s)
    } else {
        Err("Link rút gọn không dẫn tới bài hay playlist SoundCloud".into())
    }
}

async fn get_client_id(client: &Client) -> Result<String, String> {
    if let Ok(guard) = CLIENT_ID.lock() {
        if let Some(id) = guard.as_ref() {
            return Ok(id.clone());
        }
    }

    let html = client
        .get("https://soundcloud.com")
        .send()
        .await
        .map_err(|_| "Không kết nối được SoundCloud".to_string())?
        .text()
        .await
        .map_err(|_| "Không đọc được trang SoundCloud".to_string())?;

    let mut script_urls = Vec::new();
    let mut rest = html.as_str();
    while let Some(pos) = rest.find("https://a-v2.sndcdn.com/assets/") {
        rest = &rest[pos..];
        if let Some(end) = rest.find('"') {
            let candidate = &rest[..end];
            if candidate.ends_with(".js") {
                script_urls.push(candidate.to_string());
            }
            rest = &rest[end..];
        } else {
            break;
        }
    }

    for js_url in script_urls.into_iter().rev().take(6) {
        let Ok(resp) = client.get(&js_url).send().await else {
            continue;
        };
        let Ok(js) = resp.text().await else {
            continue;
        };
        if let Some(id) = extract_client_id(&js) {
            if let Ok(mut guard) = CLIENT_ID.lock() {
                *guard = Some(id.clone());
            }
            return Ok(id);
        }
    }

    Err("Không lấy được SoundCloud client_id công khai".into())
}

fn extract_client_id(js: &str) -> Option<String> {
    for needle in ["client_id:\"", "client_id=\""] {
        if let Some(pos) = js.find(needle) {
            let after = &js[pos + needle.len()..];
            if let Some(end) = after.find('"') {
                let id = &after[..end];
                if id.len() >= 16 && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    return Some(id.to_string());
                }
            }
        }
    }
    None
}

pub async fn resolve_set_tracks(client: &Client, url: &str) -> Result<Vec<Track>, String> {
    let cid = get_client_id(client).await?;
    let val: Value = client
        .get("https://api-v2.soundcloud.com/resolve")
        .query(&[("url", url), ("client_id", &cid)])
        .send()
        .await
        .map_err(|_| "Không kết nối được SoundCloud API".to_string())?
        .json()
        .await
        .map_err(|_| "SoundCloud trả về dữ liệu không hợp lệ".to_string())?;

    let mut tracks = Vec::new();
    if let Some(arr) = val.get("tracks").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(permalink) = item.get("permalink_url").and_then(|v| v.as_str()) {
                tracks.push(Track {
                    id: permalink.split(['?', '#']).next().unwrap_or(permalink).to_string(),
                    title: item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    channel: item
                        .pointer("/user/username")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    art: item
                        .get("artwork_url")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                });
            } else if let Some(id) = item.get("id").and_then(|v| v.as_u64()) {
                tracks.push(Track {
                    id: format!("https://api.soundcloud.com/tracks/{id}"),
                    title: String::new(),
                    channel: String::new(),
                    art: String::new(),
                });
            }
        }
    }
    if tracks.is_empty() {
        return Err("Không đọc được danh sách bài SoundCloud".into());
    }
    Ok(tracks)
}

#[derive(Debug, Clone)]
pub struct SoundCloudStream {
    pub url: String,
    pub is_hls: bool,
}

pub async fn resolve_audio_stream(
    client: &Client,
    track_url: &str,
) -> Result<SoundCloudStream, String> {
    let cid = get_client_id(client).await?;
    let val: Value = if track_url.starts_with("https://api.soundcloud.com/tracks/") {
        client
            .get(track_url)
            .query(&[("client_id", cid.as_str())])
            .send()
            .await
            .map_err(|_| "Không kết nối được SoundCloud".to_string())?
            .json()
            .await
            .map_err(|_| "SoundCloud trả về dữ liệu lạ".to_string())?
    } else {
        client
            .get("https://api-v2.soundcloud.com/resolve")
            .query(&[("url", track_url), ("client_id", cid.as_str())])
            .send()
            .await
            .map_err(|_| "Không kết nối được SoundCloud".to_string())?
            .json()
            .await
            .map_err(|_| "SoundCloud trả về dữ liệu lạ".to_string())?
    };

    let transcodings = val
        .pointer("/media/transcodings")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Bài này không có luồng phát công khai".to_string())?;

    // Prefer progressive MP3/AAC; fallback to HLS
    let chosen = transcodings
        .iter()
        .find(|t| {
            t.pointer("/format/protocol").and_then(|v| v.as_str()) == Some("progressive")
        })
        .or_else(|| {
            transcodings.iter().find(|t| {
                t.pointer("/format/protocol").and_then(|v| v.as_str()) == Some("hls")
            })
        })
        .ok_or_else(|| "Không tìm thấy định dạng âm thanh phù hợp".to_string())?;

    let is_hls = chosen
        .pointer("/format/protocol")
        .and_then(|v| v.as_str())
        == Some("hls");
    let stream_api_url = chosen
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Thiếu URL stream".to_string())?;

    let stream_json: Value = client
        .get(stream_api_url)
        .query(&[("client_id", cid.as_str())])
        .send()
        .await
        .map_err(|_| "Không lấy được link phát SoundCloud".to_string())?
        .json()
        .await
        .map_err(|_| "Dữ liệu stream SoundCloud không hợp lệ".to_string())?;

    let final_url = stream_json
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "SoundCloud không trả về URL phát".to_string())?
        .to_string();

    Ok(SoundCloudStream {
        url: final_url,
        is_hls,
    })
}
