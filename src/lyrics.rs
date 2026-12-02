use reqwest::Client;
use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLine {
    pub time: Duration,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct LyricsData {
    pub synced: Vec<LyricLine>,
    pub plain: Vec<String>,
    pub source: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibItem {
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    plain_lyrics: Option<String>,
}

pub async fn fetch_lyrics(client: &Client, title: &str, artist: &str) -> Result<LyricsData, String> {
    let clean_title = clean_query(title);
    if clean_title.is_empty() {
        return Err("Chưa có tên bài hát để tìm lời".into());
    }

    let resp = client
        .get("https://lrclib.net/api/search")
        .query(&[("track_name", clean_title.as_str()), ("artist_name", artist)])
        .send()
        .await
        .map_err(|e| format!("Không kết nối được LRCLib: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("LRCLib trả về HTTP {}", resp.status()));
    }

    let items: Vec<LrcLibItem> = resp
        .json()
        .await
        .map_err(|_| "LRCLib trả về dữ liệu lạ".to_string())?;

    for item in items {
        if let Some(synced) = item.synced_lyrics.filter(|s| !s.trim().is_empty()) {
            let lines = parse_lrc(&synced);
            if !lines.is_empty() {
                return Ok(LyricsData {
                    synced: lines,
                    plain: Vec::new(),
                    source: "LRCLib (Synced)".into(),
                });
            }
        }
        if let Some(plain) = item.plain_lyrics.filter(|s| !s.trim().is_empty()) {
            return Ok(LyricsData {
                synced: Vec::new(),
                plain: plain.lines().map(|l| l.to_string()).collect(),
                source: "LRCLib (Plain)".into(),
            });
        }
    }

    Err("Không tìm thấy lời bài hát".into())
}

fn clean_query(s: &str) -> String {
    let mut out = s.to_string();
    for pat in [
        "(Official Video)",
        "(Official Music Video)",
        "(Official Audio)",
        "(Lyrics)",
        "[Official Video]",
        "[Official Audio]",
        "[MV]",
    ] {
        out = out.replace(pat, "");
    }
    out.trim().to_string()
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix('[') else {
            continue;
        };
        let Some((ts, text)) = rest.split_once(']') else {
            continue;
        };
        let Some(dur) = parse_lrc_timestamp(ts) else {
            continue;
        };
        let text = text.trim().to_string();
        if !text.is_empty() {
            lines.push(LyricLine { time: dur, text });
        }
    }
    lines.sort_by_key(|l| l.time);
    lines
}

fn parse_lrc_timestamp(ts: &str) -> Option<Duration> {
    let (min_s, sec_s) = ts.split_once(':')?;
    let mins: u64 = min_s.trim().parse().ok()?;
    let secs: f64 = sec_s.trim().parse().ok()?;
    Some(Duration::from_secs_f64((mins as f64) * 60.0 + secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_lines() {
        let lrc = "[00:12.50] First line\n[01:05.00] Second line\n";
        let parsed = parse_lrc(lrc);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "First line");
        assert_eq!(parsed[1].time, Duration::from_secs(65));
    }
}
