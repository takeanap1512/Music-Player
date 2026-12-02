use crate::links::{is_soundcloud_track_url, is_video_id};
use crate::theme::ThemeId;
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub channel: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub art: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Lặp: Tắt",
            Self::All => "Lặp: Tất cả",
            Self::One => "Lặp: 1 bài",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Youtube,
    Soundcloud,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueState {
    pub shuffle: bool,
    pub repeat: Repeat,
    pub queue: Vec<Track>,
    pub current: Option<usize>,
}

impl QueueState {
    pub fn current_track(&self) -> Option<&Track> {
        self.current.and_then(|i| self.queue.get(i))
    }

    pub fn move_item(&mut self, index: usize, delta: isize) {
        let to = index as isize + delta;
        if to < 0 || to as usize >= self.queue.len() {
            return;
        }
        let to = to as usize;
        self.queue.swap(index, to);
        if self.current == Some(index) {
            self.current = Some(to);
        } else if self.current == Some(to) {
            self.current = Some(index);
        }
    }

    /// Removes a track; returns true if the removed track was currently selected.
    pub fn remove_item(&mut self, index: usize) -> bool {
        if index >= self.queue.len() {
            return false;
        }
        self.queue.remove(index);
        let Some(cur) = self.current else {
            return false;
        };
        if index < cur {
            self.current = Some(cur - 1);
            false
        } else if index > cur {
            false
        } else {
            if self.queue.is_empty() {
                self.current = None;
            } else if cur >= self.queue.len() {
                self.current = Some(self.queue.len() - 1);
            }
            true
        }
    }

    pub fn next_index(&self, auto: bool) -> Option<usize> {
        let len = self.queue.len();
        if len == 0 {
            return None;
        }
        let Some(cur) = self.current else {
            return Some(0);
        };
        if auto && self.repeat == Repeat::One {
            return Some(cur);
        }
        let wrap = self.repeat == Repeat::All || !auto;
        if self.shuffle && len > 1 {
            // Deterministic-free fast pseudo-random pick different from current
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(1);
            let step = (nanos % (len - 1)) + 1;
            return Some((cur + step) % len);
        }
        if cur + 1 < len {
            Some(cur + 1)
        } else if wrap {
            Some(0)
        } else {
            None
        }
    }

    pub fn prev_index(&self) -> Option<usize> {
        let len = self.queue.len();
        if len == 0 {
            return None;
        }
        let Some(cur) = self.current else {
            return Some(0);
        };
        if cur > 0 {
            Some(cur - 1)
        } else if self.repeat == Repeat::All {
            Some(len - 1)
        } else {
            Some(0)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerState {
    pub volume: u8,
    pub always_on_top: bool,
    pub compact: bool,
    pub source: Source,
    pub theme: ThemeId,
    pub eq_gains: [f32; 10],
    pub speed: f32,
    pub sponsorblock: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub queue: Vec<Track>,
    pub current: Option<usize>,
    pub soundcloud: QueueState,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            volume: 70,
            always_on_top: false,
            compact: false,
            source: Source::Youtube,
            theme: ThemeId::default(),
            eq_gains: [0.0; 10],
            speed: 1.0,
            sponsorblock: true,
            shuffle: false,
            repeat: Repeat::Off,
            queue: Vec::new(),
            current: None,
            soundcloud: QueueState::default(),
        }
    }
}

impl PlayerState {
    pub fn sanitize(&mut self) {
        self.volume = self.volume.min(100);
        retain_valid(&mut self.queue, &mut self.current, is_video_id);
        retain_valid(
            &mut self.soundcloud.queue,
            &mut self.soundcloud.current,
            is_soundcloud_track_url,
        );
    }

    pub fn youtube_queue(&self) -> QueueState {
        QueueState {
            shuffle: self.shuffle,
            repeat: self.repeat,
            queue: self.queue.clone(),
            current: self.current,
        }
    }

    pub fn set_youtube_queue(&mut self, q: QueueState) {
        self.shuffle = q.shuffle;
        self.repeat = q.repeat;
        self.queue = q.queue;
        self.current = q.current;
    }
}

fn retain_valid(queue: &mut Vec<Track>, current: &mut Option<usize>, valid: fn(&str) -> bool) {
    let target = current.filter(|&i| i < queue.len());
    let mut new_current = None;
    let mut index = 0usize;
    let mut write = 0usize;

    queue.retain(|track| {
        let keep = valid(&track.id);
        if keep {
            if target == Some(index) {
                new_current = Some(write);
            }
            write += 1;
        }
        index += 1;
        keep
    });

    *current = new_current;
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub api_key: String,
    pub player: PlayerState,
}

pub fn default_settings_path() -> PathBuf {
    BaseDirs::new()
        .map(|b| b.config_dir().join("dev.musicplayer.app").join("settings.json"))
        .unwrap_or_else(|| PathBuf::from("settings.json"))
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
