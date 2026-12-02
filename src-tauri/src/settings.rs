use crate::youtube::{is_video_id, Track};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerState {
    pub volume: u8,
    pub always_on_top: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub compact: bool,
    pub queue: Vec<Track>,
    pub current: Option<usize>,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            volume: 70,
            always_on_top: false,
            shuffle: false,
            repeat: Repeat::Off,
            compact: false,
            queue: Vec::new(),
            current: None,
        }
    }
}

impl PlayerState {
    pub fn sanitize(&mut self) {
        self.volume = self.volume.min(100);

        let target = self.current.filter(|&i| i < self.queue.len());
        let mut new_current = None;
        let mut index = 0usize;
        let mut write = 0usize;

        self.queue.retain(|track| {
            let keep = is_video_id(&track.id);
            if keep {
                if target == Some(index) {
                    new_current = Some(write);
                }
                write += 1;
            }
            index += 1;
            keep
        });

        self.current = new_current;
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub api_key: String,
    pub player: PlayerState,
}

pub fn load(path: &Path) -> Settings {
    let Ok(bytes) = fs::read(path) else {
        return Settings::default();
    };

    match serde_json::from_slice::<Settings>(&bytes) {
        Ok(mut settings) => {
            settings.player.sanitize();
            settings
        }
        Err(_) => {
            let _ = fs::copy(path, path.with_extension("json.bak"));
            Settings::default()
        }
    }
}

pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing file name"))?;
    let mut tmp_name = file_name.to_os_string();
    tmp_name.push(".tmp");
    let tmp_path = path.with_file_name(tmp_name);

    let data = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
    fs::write(&tmp_path, data)?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp_dir(name: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "music-player-settings-{}-{}-{n}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn track(id: &str) -> Track {
        Track {
            id: id.to_string(),
            title: format!("Title {id}"),
            channel: "Channel".to_string(),
        }
    }

    #[test]
    fn round_trip() {
        let dir = temp_dir("round-trip");
        let path = dir.join("nested").join("settings.json");

        let settings = Settings {
            api_key: "secret-key".to_string(),
            player: PlayerState {
                volume: 45,
                always_on_top: true,
                shuffle: true,
                repeat: Repeat::One,
                compact: true,
                queue: vec![track("dQw4w9WgXcQ"), track("abcDEF123_-")],
                current: Some(1),
            },
        };

        save(&path, &settings).unwrap();
        assert!(path.exists());

        let loaded = load(&path);
        assert_eq!(loaded, settings);

        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"apiKey\""));
        assert!(raw.contains("\"alwaysOnTop\""));
        assert!(raw.contains("\"one\""));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_returns_default() {
        let dir = temp_dir("missing");
        let path = dir.join("missing.json");

        let loaded = load(&path);
        assert_eq!(loaded, Settings::default());
        assert_eq!(loaded.player.volume, 70);
        assert_eq!(loaded.player.repeat, Repeat::Off);
        assert!(!path.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_creates_backup() {
        let dir = temp_dir("corrupt");
        let path = dir.join("settings.json");
        let corrupt = "{ not valid json";
        fs::write(&path, corrupt).unwrap();

        let loaded = load(&path);
        assert_eq!(loaded, Settings::default());

        let backup = dir.join("settings.json.bak");
        assert!(backup.exists());
        assert_eq!(fs::read_to_string(&backup).unwrap(), corrupt);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_clamps_volume_and_filters_queue() {
        let mut state = PlayerState {
            volume: 150,
            queue: vec![
                track("bad"),
                track("dQw4w9WgXcQ"),
                track("also_bad!11"),
                track("abcDEF123_-"),
            ],
            current: Some(3),
            ..PlayerState::default()
        };
        state.sanitize();

        assert_eq!(state.volume, 100);
        assert_eq!(
            state.queue,
            vec![track("dQw4w9WgXcQ"), track("abcDEF123_-")]
        );
        assert_eq!(state.current, Some(1));
    }

    #[test]
    fn sanitize_resets_removed_or_out_of_range_current() {
        let mut removed = PlayerState {
            volume: 55,
            queue: vec![track("dQw4w9WgXcQ"), track("short")],
            current: Some(1),
            ..PlayerState::default()
        };
        removed.sanitize();
        assert_eq!(removed.volume, 55);
        assert_eq!(removed.queue, vec![track("dQw4w9WgXcQ")]);
        assert_eq!(removed.current, None);

        let mut out_of_range = PlayerState {
            queue: vec![track("dQw4w9WgXcQ")],
            current: Some(5),
            ..PlayerState::default()
        };
        out_of_range.sanitize();
        assert_eq!(out_of_range.current, None);
    }
}
