use url::Url;

pub fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn is_list_id(id: &str) -> bool {
    id.len() >= 12
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn is_soundcloud_track_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://soundcloud.com/")
        .or_else(|| url.strip_prefix("https://api.soundcloud.com/tracks/"));
    rest.is_some_and(|rest| {
        !rest.is_empty()
            && url.len() <= 300
            && url.bytes().all(|b| b.is_ascii_graphic() && b != b'"')
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YouTubeLink {
    Video(String),
    Playlist { id: String, video_id: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundCloudLink {
    Track(String),
    Set(String),
    Short(String),
}

fn to_url(input: &str) -> Option<Url> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    Url::parse(&with_scheme).ok()
}

pub fn parse_youtube(text: &str) -> Option<YouTubeLink> {
    let input = text.trim();
    if is_video_id(input) {
        return Some(YouTubeLink::Video(input.to_string()));
    }
    let url = to_url(input)?;
    let host = url.host_str()?.to_ascii_lowercase();
    if !matches!(
        host.as_str(),
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "youtu.be"
            | "www.youtube-nocookie.com"
    ) {
        return None;
    }

    let parts: Vec<&str> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    let mut video_id = url
        .query_pairs()
        .find(|(k, _)| k == "v")
        .map(|(_, v)| v.into_owned());

    if host == "youtu.be" {
        video_id = parts.first().map(|s| (*s).to_string());
    } else if matches!(parts.first().copied(), Some("shorts" | "embed" | "live")) {
        video_id = parts.get(1).map(|s| (*s).to_string());
    }

    let video_id = video_id.filter(|id| is_video_id(id));
    let list_id = url
        .query_pairs()
        .find(|(k, _)| k == "list")
        .map(|(_, v)| v.into_owned())
        .filter(|id| is_list_id(id));

    if let Some(list) = list_id {
        return Some(YouTubeLink::Playlist { id: list, video_id });
    }
    video_id.map(YouTubeLink::Video)
}

pub fn parse_soundcloud(text: &str) -> Option<SoundCloudLink> {
    let url = to_url(text)?;
    let host = url.host_str()?.to_ascii_lowercase();
    let parts: Vec<&str> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    if host == "on.soundcloud.com" {
        return (parts.len() == 1)
            .then(|| SoundCloudLink::Short(format!("https://on.soundcloud.com/{}", parts[0])));
    }
    if host == "api.soundcloud.com" {
        if parts.len() == 2 && parts[0] == "tracks" && parts[1].bytes().all(|b| b.is_ascii_digit())
        {
            return Some(SoundCloudLink::Track(format!(
                "https://api.soundcloud.com/tracks/{}",
                parts[1]
            )));
        }
        return None;
    }

    if !matches!(
        host.as_str(),
        "soundcloud.com" | "www.soundcloud.com" | "m.soundcloud.com"
    ) || parts.len() < 2
    {
        return None;
    }

    const SC_PAGES: &[&str] = &[
        "discover", "search", "stream", "you", "charts", "upload", "settings", "messages", "tags",
        "pages",
    ];
    const SC_TABS: &[&str] = &[
        "albums",
        "sets",
        "tracks",
        "likes",
        "reposts",
        "popular-tracks",
        "followers",
        "following",
        "comments",
    ];

    if SC_PAGES.contains(&parts[0]) {
        return None;
    }

    let ends = |len: usize| {
        parts.len() == len || (parts.len() == len + 1 && parts[len].starts_with("s-"))
    };
    let clean = format!("https://soundcloud.com/{}", parts.join("/"));
    if parts[1] == "sets" {
        return (parts.len() > 2 && ends(3)).then_some(SoundCloudLink::Set(clean));
    }
    (!SC_TABS.contains(&parts[1]) && ends(2)).then_some(SoundCloudLink::Track(clean))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_youtube_links() {
        assert_eq!(
            parse_youtube("https://music.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some(YouTubeLink::Video("dQw4w9WgXcQ".into()))
        );
        assert_eq!(
            parse_youtube("https://youtu.be/dQw4w9WgXcQ"),
            Some(YouTubeLink::Video("dQw4w9WgXcQ".into()))
        );
        assert_eq!(
            parse_youtube("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RDdQw4w9WgXcQ"),
            Some(YouTubeLink::Playlist {
                id: "RDdQw4w9WgXcQ".into(),
                video_id: Some("dQw4w9WgXcQ".into())
            })
        );
    }

    #[test]
    fn parses_soundcloud_links() {
        assert_eq!(
            parse_soundcloud("https://soundcloud.com/forss/flickermood"),
            Some(SoundCloudLink::Track(
                "https://soundcloud.com/forss/flickermood".into()
            ))
        );
        assert_eq!(
            parse_soundcloud("https://on.soundcloud.com/abc123"),
            Some(SoundCloudLink::Short(
                "https://on.soundcloud.com/abc123".into()
            ))
        );
    }
}
