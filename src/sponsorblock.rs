use reqwest::Client;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct SkipSegment {
    pub segment: [f64; 2],
    #[allow(dead_code)]
    pub category: String,
}

pub async fn fetch_segments(client: &Client, video_id: &str) -> Vec<SkipSegment> {
    let Ok(resp) = client
        .get("https://sponsor.ajay.app/api/skipSegments")
        .query(&[
            ("videoID", video_id),
            ("categories", r#"["sponsor","music_offtopic","intro","outro"]"#),
        ])
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    resp.json::<Vec<SkipSegment>>().await.unwrap_or_default()
}
