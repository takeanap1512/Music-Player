#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod desktop;
mod icons;
mod links;
mod lyrics;
mod settings;
mod soundcloud;
mod sponsorblock;
mod theme;
mod youtube;

use audio::{AudioEngine, EQ_LABELS, EQ_PRESETS};
use desktop::{TrayAction, TrayController};
use eframe::egui;
use global_hotkey::{
    hotkey::{Code, HotKey},
    GlobalHotKeyEvent, GlobalHotKeyManager,
};
use icons::Icon;
use links::{parse_soundcloud, parse_youtube, SoundCloudLink, YouTubeLink};
use lyrics::LyricsData;
use reqwest::Client;
use settings::{QueueState, Settings, Source, Track};
use sponsorblock::SkipSegment;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use theme::ThemeId;
use tokio::runtime::Runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Queue,
    Search,
    Lyrics,
    Settings,
}

enum BgEvent {
    TrackBytesLoaded {
        source: Source,
        track_id: String,
        bytes: Result<Vec<u8>, String>,
    },
    TrackInfoResolved {
        source: Source,
        track: Track,
    },
    PlaylistLoaded {
        source: Source,
        tracks: Result<Vec<Track>, String>,
        start_at: usize,
    },
    SearchResults(Result<Vec<Track>, String>),
    LyricsLoaded {
        track_id: String,
        data: Result<LyricsData, String>,
    },
    SponsorSegmentsLoaded {
        track_id: String,
        segments: Vec<SkipSegment>,
    },
    Status(String, bool),
}

struct MusicApp {
    rt: Runtime,
    http: Client,
    audio: Option<AudioEngine>,
    settings_path: PathBuf,
    settings: Settings,

    tx: Sender<BgEvent>,
    rx: Receiver<BgEvent>,

    tab: NavTab,
    sidebar_open: bool,
    link_input: String,
    search_input: String,
    search_results: Vec<Track>,
    searching: bool,

    loading_track: Option<String>,
    status_msg: String,
    status_is_error: bool,
    was_playing_track: bool,

    lyrics_track_id: Option<String>,
    lyrics_data: Option<LyricsData>,
    lyrics_error: Option<String>,
    lyrics_loading: bool,
    lyrics_offset_secs: f32,

    sponsor_track_id: Option<String>,
    sponsor_segments: Vec<SkipSegment>,

    tray: Option<TrayController>,
    _hotkey_mgr: Option<GlobalHotKeyManager>,
    hk_play_pause: Option<u32>,
    hk_next: Option<u32>,
    hk_prev: Option<u32>,
}

impl MusicApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let rt = Runtime::new().expect("tokio runtime");
        let http = youtube::client();
        let settings_path = settings::default_settings_path();
        let settings = settings::load(&settings_path);
        settings.player.theme.apply(&cc.egui_ctx);

        let audio = AudioEngine::new(
            settings.player.volume,
            settings.player.eq_gains,
            settings.player.speed,
        )
        .ok();

        let (tx, rx) = mpsc::channel();

        let mut hotkey_mgr = GlobalHotKeyManager::new().ok();
        let (mut hk_play_pause, mut hk_next, mut hk_prev) = (None, None, None);
        if let Some(ref mgr) = hotkey_mgr {
            let pp = HotKey::new(None, Code::MediaPlayPause);
            if mgr.register(pp).is_ok() {
                hk_play_pause = Some(pp.id());
            }
            let nx = HotKey::new(None, Code::MediaTrackNext);
            if mgr.register(nx).is_ok() {
                hk_next = Some(nx.id());
            }
            let pv = HotKey::new(None, Code::MediaTrackPrevious);
            if mgr.register(pv).is_ok() {
                hk_prev = Some(pv.id());
            }
        }
        if hotkey_mgr.is_some() && hk_play_pause.is_none() && hk_next.is_none() && hk_prev.is_none()
        {
            hotkey_mgr = None;
        }

        if settings.player.always_on_top {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                    egui::WindowLevel::AlwaysOnTop,
                ));
        }

        Self {
            rt,
            http,
            audio,
            settings_path,
            settings,
            tx,
            rx,
            tab: NavTab::Queue,
            sidebar_open: true,
            link_input: String::new(),
            search_input: String::new(),
            search_results: Vec::new(),
            searching: false,
            loading_track: None,
            status_msg: String::new(),
            status_is_error: false,
            was_playing_track: false,
            lyrics_track_id: None,
            lyrics_data: None,
            lyrics_error: None,
            lyrics_loading: false,
            lyrics_offset_secs: 0.0,
            sponsor_track_id: None,
            sponsor_segments: Vec::new(),
            tray: TrayController::new(),
            _hotkey_mgr: hotkey_mgr,
            hk_play_pause,
            hk_next,
            hk_prev,
        }
    }

    fn save_settings(&self) {
        let _ = settings::save(&self.settings_path, &self.settings);
    }

    fn active_queue(&self) -> QueueState {
        match self.settings.player.source {
            Source::Youtube => self.settings.player.youtube_queue(),
            Source::Soundcloud => self.settings.player.soundcloud.clone(),
        }
    }

    fn set_active_queue(&mut self, q: QueueState) {
        match self.settings.player.source {
            Source::Youtube => self.settings.player.set_youtube_queue(q),
            Source::Soundcloud => self.settings.player.soundcloud = q,
        }
        self.save_settings();
    }

    fn set_status(&mut self, msg: impl Into<String>, err: bool) {
        self.status_msg = msg.into();
        self.status_is_error = err;
    }

    fn play_index(&mut self, ctx: &egui::Context, index: usize) {
        let mut q = self.active_queue();
        if index >= q.queue.len() {
            return;
        }
        q.current = Some(index);
        let track = q.queue[index].clone();
        let source = self.settings.player.source;
        self.set_active_queue(q);

        self.loading_track = Some(track.id.clone());
        self.was_playing_track = false;
        self.set_status(
            format!(
                "Đang tải: {}",
                if track.title.is_empty() {
                    &track.id
                } else {
                    &track.title
                }
            ),
            false,
        );

        let tx = self.tx.clone();
        let http = self.http.clone();
        let ctx_c = ctx.clone();
        let id = track.id.clone();

        // Reset & fetch lyrics for this track
        self.lyrics_track_id = Some(id.clone());
        self.lyrics_data = None;
        self.lyrics_error = None;
        self.lyrics_loading = !track.title.is_empty();
        self.lyrics_offset_secs = 0.0;
        if !track.title.is_empty() {
            let l_tx = self.tx.clone();
            let l_http = self.http.clone();
            let l_ctx = ctx.clone();
            let l_id = id.clone();
            let l_title = track.title.clone();
            let l_artist = track.channel.clone();
            self.rt.spawn(async move {
                let data = lyrics::fetch_lyrics(&l_http, &l_title, &l_artist).await;
                let _ = l_tx.send(BgEvent::LyricsLoaded {
                    track_id: l_id,
                    data,
                });
                l_ctx.request_repaint();
            });
        }

        // Fetch SponsorBlock segments for YouTube tracks
        self.sponsor_track_id = Some(id.clone());
        self.sponsor_segments.clear();
        if source == Source::Youtube && self.settings.player.sponsorblock {
            let s_tx = self.tx.clone();
            let s_http = self.http.clone();
            let s_ctx = ctx.clone();
            let s_id = id.clone();
            self.rt.spawn(async move {
                let segments = sponsorblock::fetch_segments(&s_http, &s_id).await;
                let _ = s_tx.send(BgEvent::SponsorSegmentsLoaded {
                    track_id: s_id,
                    segments,
                });
                s_ctx.request_repaint();
            });
        }

        self.rt.spawn(async move {
            let res = match source {
                Source::Youtube => match youtube::resolve_audio_stream(&http, &id).await {
                    Ok(stream) => {
                        audio::fetch_audio_bytes(
                            &http,
                            &stream.url,
                            false,
                            stream.user_agent.as_deref(),
                        )
                        .await
                    }
                    Err(e) => Err(e),
                },
                Source::Soundcloud => match soundcloud::resolve_audio_stream(&http, &id).await {
                    Ok(stream) => {
                        audio::fetch_audio_bytes(&http, &stream.url, stream.is_hls, None).await
                    }
                    Err(e) => Err(e),
                },
            };
            let _ = tx.send(BgEvent::TrackBytesLoaded {
                source,
                track_id: id,
                bytes: res,
            });
            ctx_c.request_repaint();
        });
    }

    fn toggle_play(&mut self, ctx: &egui::Context) {
        let q = self.active_queue();
        if q.queue.is_empty() {
            return;
        }
        if let Some(ref audio) = self.audio {
            if !audio.is_empty() {
                if audio.is_paused() {
                    audio.play();
                } else {
                    audio.pause();
                }
                return;
            }
        }
        let idx = q.current.unwrap_or(0);
        self.play_index(ctx, idx);
    }

    fn skip_next(&mut self, ctx: &egui::Context, auto: bool) {
        let q = self.active_queue();
        if let Some(next) = q.next_index(auto) {
            self.play_index(ctx, next);
        } else if let Some(ref mut audio) = self.audio {
            audio.stop();
            self.was_playing_track = false;
        }
    }

    fn skip_prev(&mut self, ctx: &egui::Context) {
        let q = self.active_queue();
        if let Some(prev) = q.prev_index() {
            self.play_index(ctx, prev);
        }
    }

    fn submit_link(&mut self, ctx: &egui::Context) {
        let input = self.link_input.trim().to_string();
        if input.is_empty() {
            return;
        }
        let source = self.settings.player.source;
        let tx = self.tx.clone();
        let http = self.http.clone();
        let ctx_c = ctx.clone();

        match source {
            Source::Youtube => match parse_youtube(&input) {
                Some(YouTubeLink::Video(id)) => {
                    self.link_input.clear();
                    let track = Track {
                        id: id.clone(),
                        title: String::new(),
                        channel: String::new(),
                        art: youtube::thumbnail_url(&id),
                    };
                    let mut q = self.active_queue();
                    let was_empty = q.queue.is_empty();
                    let idx = q.queue.len();
                    q.queue.push(track);
                    self.set_active_queue(q);
                    if was_empty {
                        self.play_index(ctx, idx);
                    }
                    self.rt.spawn(async move {
                        if let Ok(info) = youtube::video_info(&http, &id).await {
                            let _ = tx.send(BgEvent::TrackInfoResolved {
                                source: Source::Youtube,
                                track: info,
                            });
                            ctx_c.request_repaint();
                        }
                    });
                }
                Some(YouTubeLink::Playlist { id, video_id }) => {
                    self.link_input.clear();
                    self.set_status("Đang đọc playlist YouTube…", false);
                    self.rt.spawn(async move {
                        let res = youtube::playlist_tracks(&http, &id).await;
                        let start_at = match (&res, &video_id) {
                            (Ok(list), Some(vid)) => {
                                list.iter().position(|t| &t.id == vid).unwrap_or(0)
                            }
                            _ => 0,
                        };
                        let _ = tx.send(BgEvent::PlaylistLoaded {
                            source: Source::Youtube,
                            tracks: res,
                            start_at,
                        });
                        ctx_c.request_repaint();
                    });
                }
                None => self.set_status("Không nhận ra link YouTube này", true),
            },
            Source::Soundcloud => match parse_soundcloud(&input) {
                Some(SoundCloudLink::Track(url)) => {
                    self.link_input.clear();
                    let track = Track {
                        id: url.clone(),
                        title: String::new(),
                        channel: String::new(),
                        art: String::new(),
                    };
                    let mut q = self.active_queue();
                    let was_empty = q.queue.is_empty();
                    let idx = q.queue.len();
                    q.queue.push(track);
                    self.set_active_queue(q);
                    if was_empty {
                        self.play_index(ctx, idx);
                    }
                    self.rt.spawn(async move {
                        if let Ok(info) = soundcloud::track_info(&http, &url).await {
                            let _ = tx.send(BgEvent::TrackInfoResolved {
                                source: Source::Soundcloud,
                                track: info,
                            });
                            ctx_c.request_repaint();
                        }
                    });
                }
                Some(SoundCloudLink::Set(url)) => {
                    self.link_input.clear();
                    self.set_status("Đang đọc playlist SoundCloud…", false);
                    self.rt.spawn(async move {
                        let res = soundcloud::resolve_set_tracks(&http, &url).await;
                        let _ = tx.send(BgEvent::PlaylistLoaded {
                            source: Source::Soundcloud,
                            tracks: res,
                            start_at: 0,
                        });
                        ctx_c.request_repaint();
                    });
                }
                Some(SoundCloudLink::Short(short_url)) => {
                    self.link_input.clear();
                    self.set_status("Đang mở link rút gọn SoundCloud…", false);
                    self.rt.spawn(async move {
                        match soundcloud::resolve_short(&http, &short_url).await {
                            Ok(resolved) => match parse_soundcloud(&resolved) {
                                Some(SoundCloudLink::Set(set_url)) => {
                                    let res = soundcloud::resolve_set_tracks(&http, &set_url).await;
                                    let _ = tx.send(BgEvent::PlaylistLoaded {
                                        source: Source::Soundcloud,
                                        tracks: res,
                                        start_at: 0,
                                    });
                                }
                                Some(SoundCloudLink::Track(trk_url)) => {
                                    let info = soundcloud::track_info(&http, &trk_url)
                                        .await
                                        .unwrap_or(Track {
                                            id: trk_url,
                                            title: String::new(),
                                            channel: String::new(),
                                            art: String::new(),
                                        });
                                    let _ = tx.send(BgEvent::PlaylistLoaded {
                                        source: Source::Soundcloud,
                                        tracks: Ok(vec![info]),
                                        start_at: 0,
                                    });
                                }
                                _ => {
                                    let _ = tx.send(BgEvent::Status(
                                        "Link rút gọn không phải bài/playlist hợp lệ".into(),
                                        true,
                                    ));
                                }
                            },
                            Err(e) => {
                                let _ = tx.send(BgEvent::Status(e, true));
                            }
                        }
                        ctx_c.request_repaint();
                    });
                }
                None => self.set_status("Không nhận ra link SoundCloud này", true),
            },
        }
    }

    fn run_search(&mut self, ctx: &egui::Context) {
        let query = self.search_input.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.searching = true;
        self.search_results.clear();
        let tx = self.tx.clone();
        let http = self.http.clone();
        let ctx_c = ctx.clone();
        self.rt.spawn(async move {
            let res = youtube::search(&http, &query).await;
            let _ = tx.send(BgEvent::SearchResults(res));
            ctx_c.request_repaint();
        });
    }

    fn process_events(&mut self, ctx: &egui::Context) {
        let mut tray_actions = Vec::new();
        if let Some(ref tray) = self.tray {
            while let Some(action) = tray.poll() {
                tray_actions.push(action);
            }
        }
        for action in tray_actions {
            match action {
                TrayAction::TogglePlay => self.toggle_play(ctx),
                TrayAction::Next => self.skip_next(ctx, false),
                TrayAction::Prev => self.skip_prev(ctx),
                TrayAction::ToggleShow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state == global_hotkey::HotKeyState::Pressed {
                if Some(ev.id) == self.hk_play_pause {
                    self.toggle_play(ctx);
                } else if Some(ev.id) == self.hk_next {
                    self.skip_next(ctx, false);
                } else if Some(ev.id) == self.hk_prev {
                    self.skip_prev(ctx);
                }
            }
        }

        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                BgEvent::TrackBytesLoaded {
                    source,
                    track_id,
                    bytes,
                } => {
                    if self.settings.player.source != source
                        || self.loading_track.as_deref() != Some(track_id.as_str())
                    {
                        continue;
                    }
                    self.loading_track = None;
                    match bytes {
                        Ok(data) => {
                            if let Some(ref mut audio) = self.audio {
                                match audio.load_bytes(data) {
                                    Ok(()) => {
                                        self.was_playing_track = true;
                                        self.set_status("", false);
                                    }
                                    Err(e) => self.set_status(e, true),
                                }
                            } else {
                                self.set_status("Không có thiết bị âm thanh", true);
                            }
                        }
                        Err(e) => {
                            self.set_status(format!("Lỗi phát bài: {e}"), true);
                        }
                    }
                }
                BgEvent::TrackInfoResolved { source, track } => {
                    let mut q = match source {
                        Source::Youtube => self.settings.player.youtube_queue(),
                        Source::Soundcloud => self.settings.player.soundcloud.clone(),
                    };
                    if let Some(existing) = q.queue.iter_mut().find(|t| t.id == track.id) {
                        if existing.title.is_empty() {
                            existing.title = track.title;
                        }
                        if existing.channel.is_empty() {
                            existing.channel = track.channel;
                        }
                        if existing.art.is_empty() {
                            existing.art = track.art;
                        }
                    }
                    match source {
                        Source::Youtube => self.settings.player.set_youtube_queue(q),
                        Source::Soundcloud => self.settings.player.soundcloud = q,
                    }
                    self.save_settings();
                }
                BgEvent::PlaylistLoaded {
                    source,
                    tracks,
                    start_at,
                } => match tracks {
                    Ok(list) => {
                        let count = list.len();
                        let mut q = match source {
                            Source::Youtube => self.settings.player.youtube_queue(),
                            Source::Soundcloud => self.settings.player.soundcloud.clone(),
                        };
                        let was_empty = q.queue.is_empty();
                        let first = q.queue.len();
                        q.queue.extend(list);
                        match source {
                            Source::Youtube => self.settings.player.set_youtube_queue(q),
                            Source::Soundcloud => self.settings.player.soundcloud = q,
                        }
                        self.save_settings();
                        self.set_status(format!("Đã thêm {count} bài"), false);
                        if was_empty && self.settings.player.source == source {
                            self.play_index(ctx, first + start_at);
                        }
                    }
                    Err(e) => self.set_status(e, true),
                },
                BgEvent::SearchResults(res) => {
                    self.searching = false;
                    match res {
                        Ok(list) => {
                            if list.is_empty() {
                                self.set_status("Không có kết quả", false);
                            } else {
                                self.set_status("", false);
                            }
                            self.search_results = list;
                        }
                        Err(e) => self.set_status(e, true),
                    }
                }
                BgEvent::LyricsLoaded { track_id, data } => {
                    if self.lyrics_track_id.as_deref() == Some(track_id.as_str()) {
                        self.lyrics_loading = false;
                        match data {
                            Ok(d) => {
                                self.lyrics_data = Some(d);
                                self.lyrics_error = None;
                            }
                            Err(e) => {
                                self.lyrics_data = None;
                                self.lyrics_error = Some(e);
                            }
                        }
                    }
                }
                BgEvent::SponsorSegmentsLoaded { track_id, segments } => {
                    if self.sponsor_track_id.as_deref() == Some(track_id.as_str()) {
                        self.sponsor_segments = segments;
                    }
                }
                BgEvent::Status(msg, err) => self.set_status(msg, err),
            }
        }

        // SponsorBlock auto-skip
        if self.settings.player.sponsorblock && !self.sponsor_segments.is_empty() {
            if let Some(ref audio) = self.audio {
                let pos = audio.position().as_secs_f64();
                for seg in &self.sponsor_segments {
                    if pos >= seg.segment[0] && pos + 0.5 < seg.segment[1] {
                        let _ = audio.try_seek(Duration::from_secs_f64(seg.segment[1]));
                        break;
                    }
                }
            }
        }

        // Auto-advance when current track finishes
        if self.was_playing_track && self.loading_track.is_none() {
            if let Some(ref audio) = self.audio {
                if audio.is_empty() {
                    self.was_playing_track = false;
                    self.skip_next(ctx, true);
                }
            }
        }
    }
}

impl eframe::App for MusicApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.process_events(&ctx);

        if self.was_playing_track {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        if self.settings.player.compact {
            self.render_mini_player(&ctx, ui);
            return;
        }

        // Left collapsible sidebar (ytm-rs style)
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(if self.sidebar_open { 170.0 } else { 52.0 })
            .show(ui, |ui| self.render_sidebar(&ctx, ui));

        // Bottom Now Playing bar (no videoplayer!)
        egui::Panel::bottom("player_bar")
            .exact_size(86.0)
            .show(ui, |ui| {
                self.render_bottom_bar(&ctx, ui);
            });

        // Main content area
        egui::CentralPanel::default().show(ui, |ui| {
            if !self.status_msg.is_empty() {
                self.status_label(ui);
                ui.add_space(4.0);
            }

            match self.tab {
                NavTab::Queue => self.render_queue_tab(&ctx, ui),
                NavTab::Search => self.render_search_tab(&ctx, ui),
                NavTab::Lyrics => self.render_lyrics_tab(&ctx, ui),
                NavTab::Settings => self.render_settings_tab(&ctx, ui),
            }
        });
    }
}

impl MusicApp {
    fn render_sidebar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let open = self.sidebar_open;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let icon = if open {
                Icon::ChevronLeft
            } else {
                Icon::ChevronRight
            };
            if icons::button(ui, icon, 30.0, false, "Thu gọn/Mở rộng").clicked() {
                self.sidebar_open = !self.sidebar_open;
            }
            if open {
                ui.strong("Music Player");
            }
        });
        ui.separator();

        if open {
            ui.label(egui::RichText::new("Nguồn nhạc").small().weak());
        }
        let is_yt = self.settings.player.source == Source::Youtube;
        if icons::nav_item(ui, Icon::Music, "YouTube Music", is_yt, open).clicked() {
            self.switch_source(Source::Youtube);
        }
        if icons::nav_item(ui, Icon::Cloud, "SoundCloud", !is_yt, open).clicked() {
            self.switch_source(Source::Soundcloud);
        }

        ui.add_space(8.0);
        ui.separator();
        if open {
            ui.label(egui::RichText::new("Chức năng").small().weak());
        }
        let tabs = [
            (NavTab::Queue, Icon::Queue, "Hàng đợi"),
            (NavTab::Search, Icon::Search, "Tìm kiếm"),
            (NavTab::Lyrics, Icon::Mic, "Lời bài hát"),
            (NavTab::Settings, Icon::Gear, "Cài đặt"),
        ];
        for (tab, icon, label) in tabs {
            // Search is only available for YouTube Music.
            if tab == NavTab::Search && self.settings.player.source != Source::Youtube {
                continue;
            }
            if icons::nav_item(ui, icon, label, self.tab == tab, open).clicked() {
                self.tab = tab;
            }
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(6.0);
            if icons::nav_item(ui, Icon::MiniPlayer, "Mini Player", false, open).clicked() {
                self.set_compact(ctx, true);
            }
            let pinned = self.settings.player.always_on_top;
            let label = if pinned { "Đang ghim" } else { "Ghim cửa sổ" };
            if icons::nav_item(ui, Icon::Pin, label, pinned, open).clicked() {
                self.settings.player.always_on_top = !pinned;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if pinned {
                    egui::WindowLevel::Normal
                } else {
                    egui::WindowLevel::AlwaysOnTop
                }));
                self.save_settings();
            }
        });
    }

    fn switch_source(&mut self, source: Source) {
        if self.settings.player.source == source {
            return;
        }
        if let Some(ref audio) = self.audio {
            audio.pause();
        }
        self.settings.player.source = source;
        if source == Source::Soundcloud && self.tab == NavTab::Search {
            self.tab = NavTab::Queue;
        }
        self.save_settings();
    }

    fn set_compact(&mut self, ctx: &egui::Context, compact: bool) {
        self.settings.player.compact = compact;
        self.save_settings();
        let size = if compact {
            egui::vec2(340.0, 140.0)
        } else {
            egui::vec2(780.0, 560.0)
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    }

    fn is_idle(&self) -> bool {
        self.audio
            .as_ref()
            .is_none_or(|a| a.is_paused() || a.is_empty())
    }

    fn status_label(&self, ui: &mut egui::Ui) {
        let color = if self.status_is_error {
            egui::Color32::from_rgb(242, 119, 123)
        } else {
            egui::Color32::from_rgb(232, 163, 61)
        };
        let text = egui::RichText::new(&self.status_msg).color(color);
        // Truncated labels show the full text on hover.
        ui.add(egui::Label::new(text).truncate());
    }

    fn transport_buttons(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if icons::button(ui, Icon::Prev, 30.0, false, "Bài trước").clicked() {
            self.skip_prev(ctx);
        }
        let (icon, hint) = if self.is_idle() {
            (Icon::Play, "Phát")
        } else {
            (Icon::Pause, "Tạm dừng")
        };
        if icons::button(ui, icon, 34.0, true, hint).clicked() {
            self.toggle_play(ctx);
        }
        if icons::button(ui, Icon::Next, 30.0, false, "Bài tiếp theo").clicked() {
            self.skip_next(ctx, false);
        }
    }

    fn volume_slider(&mut self, ui: &mut egui::Ui) {
        let mut vol = self.settings.player.volume as f32;
        let resp = ui
            .add(egui::Slider::new(&mut vol, 0.0..=100.0).show_value(false))
            .on_hover_text(format!("Âm lượng {}%", self.settings.player.volume));
        if resp.changed() {
            self.settings.player.volume = vol as u8;
            if let Some(ref audio) = self.audio {
                audio.set_volume(self.settings.player.volume);
            }
            self.save_settings();
        }
    }

    fn render_mini_player(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            let current = self.active_queue().current_track().cloned();
            ui.horizontal(|ui| {
                if let Some(ref t) = current {
                    cover(ui, &t.art, 48.0);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::button(ui, Icon::Expand, 28.0, false, "Mở rộng").clicked() {
                        self.set_compact(ctx, false);
                    }
                    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        track_labels(ui, current.as_ref());
                    });
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                self.transport_buttons(ctx, ui);
                ui.add_space(6.0);
                ui.spacing_mut().slider_width = (ui.available_width() - 16.0).max(40.0);
                self.volume_slider(ui);
            });
            if !self.status_msg.is_empty() {
                self.status_label(ui);
            }
        });
    }

    fn render_bottom_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let current = self.active_queue().current_track().cloned();
        let full = ui.available_rect_before_wrap();
        let side = (full.width() * 0.28).clamp(110.0, 260.0);
        let volume_w = side.min(150.0);
        let gap = 8.0;

        let left = egui::Rect::from_min_size(full.min, egui::vec2(side, full.height()));
        let right = egui::Rect::from_min_max(
            egui::pos2(full.right() - volume_w, full.top()),
            full.max,
        );
        let center = egui::Rect::from_min_max(
            egui::pos2(left.right() + gap, full.top()),
            egui::pos2(right.left() - gap, full.bottom()),
        );
        let row = egui::Layout::left_to_right(egui::Align::Center);

        // Left: cover art, title, artist
        ui.scope_builder(egui::UiBuilder::new().max_rect(left).layout(row), |ui| {
            ui.set_clip_rect(left.intersect(ui.clip_rect()));
            if let Some(ref t) = current {
                cover(ui, &t.art, 52.0);
            }
            ui.vertical(|ui| {
                ui.add_space((full.height() - 36.0).max(0.0) / 2.0);
                track_labels(ui, current.as_ref());
            });
        });

        // Center: transport buttons above the seek bar
        ui.scope_builder(egui::UiBuilder::new().max_rect(center), |ui| {
            ui.add_space((full.height() - 62.0).max(0.0) / 2.0);
            ui.horizontal(|ui| {
                // shuffle + prev + play + next + repeat, with spacing
                let buttons = 30.0 * 4.0 + 34.0 + ui.spacing().item_spacing.x * 4.0;
                ui.add_space((center.width() - buttons).max(0.0) / 2.0);
                let mut q = self.active_queue();
                if icons::button(ui, Icon::Shuffle, 30.0, q.shuffle, "Trộn bài").clicked() {
                    q.shuffle = !q.shuffle;
                    self.set_active_queue(q);
                }
                self.transport_buttons(ctx, ui);
                let mut q = self.active_queue();
                let icon = if q.repeat == settings::Repeat::One {
                    Icon::RepeatOne
                } else {
                    Icon::Repeat
                };
                let on = q.repeat != settings::Repeat::Off;
                if icons::button(ui, icon, 30.0, on, q.repeat.label()).clicked() {
                    q.repeat = q.repeat.cycle();
                    self.set_active_queue(q);
                }
            });

            let total = self
                .audio
                .as_ref()
                .filter(|a| !a.is_empty())
                .and_then(|a| a.total_duration());
            let total_s = total.map_or(0.0, |t| t.as_secs_f32());
            let mut pos_s = match (&self.audio, total) {
                (Some(a), Some(_)) => a.position().as_secs_f32().min(total_s),
                _ => 0.0,
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(fmt_time(pos_s as u64)).small().weak());
                ui.spacing_mut().slider_width = (ui.available_width() - 52.0).max(40.0);
                let slider = ui.add_enabled(
                    total.is_some(),
                    egui::Slider::new(&mut pos_s, 0.0..=total_s.max(1.0)).show_value(false),
                );
                if slider.changed() {
                    if let Some(ref audio) = self.audio {
                        let _ = audio.try_seek(Duration::from_secs_f32(pos_s));
                    }
                }
                ui.label(egui::RichText::new(fmt_time(total_s as u64)).small().weak());
            });
        });

        // Right: volume
        let rtl = egui::Layout::right_to_left(egui::Align::Center);
        ui.scope_builder(egui::UiBuilder::new().max_rect(right).layout(rtl), |ui| {
            ui.spacing_mut().slider_width = (volume_w - 44.0).max(40.0);
            self.volume_slider(ui);
            icons::button(ui, Icon::Volume, 24.0, false, "Âm lượng");
        });
    }

    fn render_queue_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let hint = match self.settings.player.source {
                Source::Youtube => "Dán link video, playlist hoặc Mix (RD...) YouTube...",
                Source::Soundcloud => "Dán link bài, playlist hoặc on.soundcloud.com...",
            };
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.link_input)
                    .hint_text(hint)
                    .desired_width(ui.available_width() - 75.0),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Thêm").clicked() || enter {
                self.submit_link(ctx);
            }
        });
        ui.add_space(8.0);

        let mut q = self.active_queue();
        if q.queue.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label("Hàng đợi trống. Dán link ở trên hoặc tìm bài ở tab Tìm kiếm.");
            });
            return;
        }

        let mut play_req = None;
        let mut move_req = None;
        let mut remove_req = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (i, track) in q.queue.iter().enumerate() {
                    let is_cur = q.current == Some(i);
                    ui.horizontal(|ui| {
                        cover(ui, &track.art, 40.0);
                        // Buttons are laid out first so the title only gets what is left.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(8.0);
                            if icons::button(ui, Icon::Close, 26.0, false, "Xóa").clicked() {
                                remove_req = Some(i);
                            }
                            if icons::button(ui, Icon::Down, 26.0, false, "Xuống").clicked() {
                                move_req = Some((i, 1));
                            }
                            if icons::button(ui, Icon::Up, 26.0, false, "Lên").clicked() {
                                move_req = Some((i, -1));
                            }
                            let label_text = if track.title.is_empty() {
                                track.id.clone()
                            } else if track.channel.is_empty() {
                                track.title.clone()
                            } else {
                                format!("{} — {}", track.title, track.channel)
                            };
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                if ui
                                    .add(egui::Button::selectable(is_cur, label_text).truncate())
                                    .clicked()
                                {
                                    play_req = Some(i);
                                }
                            });
                        });
                    });
                }
            });

        if let Some(idx) = play_req {
            self.play_index(ctx, idx);
        } else if let Some((idx, delta)) = move_req {
            q.move_item(idx, delta);
            self.set_active_queue(q);
        } else if let Some(idx) = remove_req {
            let removed_cur = q.remove_item(idx);
            let next_idx = q.current;
            self.set_active_queue(q);
            if removed_cur {
                if let Some(n) = next_idx {
                    self.play_index(ctx, n);
                } else if let Some(ref mut audio) = self.audio {
                    audio.stop();
                    self.was_playing_track = false;
                }
            }
        }
    }

    fn render_search_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.search_input)
                    .hint_text("Tìm bài hát trên YouTube Music (không cần API key)...")
                    .desired_width(ui.available_width() - 75.0),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Tìm").clicked() || enter {
                self.run_search(ctx);
            }
        });
        ui.add_space(8.0);

        if self.searching {
            ui.spinner();
            return;
        }

        let mut play_now = None;
        let mut add_queue = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for track in &self.search_results {
                    ui.horizontal(|ui| {
                        cover(ui, &track.art, 40.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(8.0);
                            if icons::button(ui, Icon::Plus, 28.0, false, "Thêm vào hàng đợi")
                                .clicked()
                            {
                                add_queue = Some(track.clone());
                            }
                            if icons::button(ui, Icon::Play, 28.0, false, "Phát ngay").clicked() {
                                play_now = Some(track.clone());
                            }
                            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                track_labels(ui, Some(track));
                            });
                        });
                    });
                    ui.separator();
                }
            });

        if let Some(track) = play_now {
            let mut q = self.active_queue();
            let idx = q.queue.len();
            q.queue.push(track);
            self.set_active_queue(q);
            self.play_index(ctx, idx);
        } else if let Some(track) = add_queue {
            let mut q = self.active_queue();
            let was_empty = q.queue.is_empty();
            let idx = q.queue.len();
            q.queue.push(track);
            self.set_active_queue(q);
            self.set_status("Đã thêm vào hàng đợi", false);
            if was_empty {
                self.play_index(ctx, idx);
            }
        }
    }

    fn render_lyrics_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let q = self.active_queue();
        let Some(track) = q.current_track().cloned() else {
            ui.centered_and_justified(|ui| {
                ui.label("Chưa có bài hát nào đang phát.");
            });
            return;
        };

        // Header with pulsing cover art + timing offset
        ui.horizontal(|ui| {
            if !track.art.is_empty() {
                let pulse = (ctx.input(|i| i.time) * 2.0).sin() as f32 * 1.5;
                let size = 64.0 + pulse;
                ui.add(
                    egui::Image::new(&track.art)
                        .fit_to_exact_size(egui::vec2(size, size))
                        .corner_radius(10.0),
                );
            }
            ui.vertical(|ui| {
                ui.heading(if track.title.is_empty() {
                    &track.id
                } else {
                    &track.title
                });
                ui.label(egui::RichText::new(&track.channel).weak());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Độ trễ lời:").small());
                    if ui.small_button("-0.5s").clicked() {
                        self.lyrics_offset_secs -= 0.5;
                    }
                    ui.label(egui::RichText::new(format!("{:+.1}s", self.lyrics_offset_secs)).small());
                    if ui.small_button("+0.5s").clicked() {
                        self.lyrics_offset_secs += 0.5;
                    }
                });
            });
        });
        ui.separator();

        if self.lyrics_loading {
            ui.spinner();
            return;
        }
        if let Some(ref err) = self.lyrics_error {
            ui.label(egui::RichText::new(err).weak());
            return;
        }
        let Some(ref data) = self.lyrics_data else {
            ui.label(egui::RichText::new("Không có lời bài hát.").weak());
            return;
        };

        let pos = self
            .audio
            .as_ref()
            .map(|a| a.position().as_secs_f32() + self.lyrics_offset_secs)
            .unwrap_or(0.0);
        let accent = self.settings.player.theme.accent();

        egui::ScrollArea::vertical().show(ui, |ui| {
            if !data.synced.is_empty() {
                let active_idx = data
                    .synced
                    .iter()
                    .rposition(|l| l.time.as_secs_f32() <= pos);
                for (i, line) in data.synced.iter().enumerate() {
                    let is_active = active_idx == Some(i);
                    let text = if is_active {
                        egui::RichText::new(&line.text)
                            .size(18.0)
                            .strong()
                            .color(accent)
                    } else {
                        egui::RichText::new(&line.text).size(15.0).weak()
                    };
                    let resp = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
                    if resp.clicked() {
                        if let Some(ref audio) = self.audio {
                            let _ = audio.try_seek(line.time);
                        }
                    }
                    ui.add_space(4.0);
                }
            } else {
                for line in &data.plain {
                    ui.label(egui::RichText::new(line).size(15.0));
                }
            }
            ui.add_space(12.0);
            ui.label(egui::RichText::new(&data.source).small().weak());
        });
    }

    fn render_settings_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Cài đặt");
            ui.add_space(8.0);

            // Themes
            ui.strong("Giao diện (Themes)");
            ui.horizontal_wrapped(|ui| {
                for theme in ThemeId::ALL {
                    if ui
                        .selectable_label(self.settings.player.theme == theme, theme.name())
                        .clicked()
                    {
                        self.settings.player.theme = theme;
                        theme.apply(ctx);
                        self.save_settings();
                    }
                }
            });

            ui.add_space(12.0);
            ui.separator();

            // 10-Band Equalizer
            ui.strong("Equalizer 10 dải tần (dB)");
            ui.horizontal_wrapped(|ui| {
                for (name, preset) in EQ_PRESETS {
                    if ui.button(name).clicked() {
                        self.settings.player.eq_gains = preset;
                        if let Some(ref audio) = self.audio {
                            audio.set_eq_gains(preset);
                        }
                        self.save_settings();
                    }
                }
            });
            ui.add_space(4.0);
            let mut eq_changed = false;
            for i in 0..10 {
                ui.horizontal(|ui| {
                    ui.label(format!("{:>3} Hz", EQ_LABELS[i]));
                    if ui
                        .add(
                            egui::Slider::new(&mut self.settings.player.eq_gains[i], -12.0..=12.0)
                                .suffix(" dB"),
                        )
                        .changed()
                    {
                        eq_changed = true;
                    }
                });
            }
            if eq_changed {
                if let Some(ref audio) = self.audio {
                    audio.set_eq_gains(self.settings.player.eq_gains);
                }
                self.save_settings();
            }

            ui.add_space(12.0);
            ui.separator();

            // Playback speed & SponsorBlock
            ui.strong("Phát nhạc & Tiện ích");
            if ui
                .add(
                    egui::Slider::new(&mut self.settings.player.speed, 0.5..=2.0)
                        .text("Tốc độ phát")
                        .suffix("x"),
                )
                .changed()
            {
                if let Some(ref audio) = self.audio {
                    audio.set_speed(self.settings.player.speed);
                }
                self.save_settings();
            }

            if ui
                .checkbox(
                    &mut self.settings.player.sponsorblock,
                    "SponsorBlock: Tự động bỏ qua đoạn quảng cáo / nói chuyện trên YouTube",
                )
                .changed()
            {
                self.save_settings();
            }

            ui.add_space(12.0);
            ui.separator();
            ui.label(egui::RichText::new("• Thuần Rust (egui + rodio), không WebView2, không videoplayer.").small().weak());
            ui.label(egui::RichText::new("• Tìm kiếm YouTube Music không cần API key.").small().weak());
            ui.label(egui::RichText::new("• Phím tắt toàn cục: Media Play/Pause, Next, Previous.").small().weak());
            ui.label(
                egui::RichText::new(format!("Tệp cấu hình: {}", self.settings_path.display()))
                    .small()
                    .weak(),
            );
        });
    }
}

/// Square thumbnail; keeps the row aligned when a track has no artwork.
fn cover(ui: &mut egui::Ui, art: &str, size: f32) {
    if art.is_empty() {
        ui.allocate_space(egui::vec2(size, size));
    } else {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        egui::Image::new(art)
            .maintain_aspect_ratio(false)
            .corner_radius(6.0)
            .paint_at(ui, rect);
    }
}

/// Title over artist, each cut off with an ellipsis when too long.
fn track_labels(ui: &mut egui::Ui, track: Option<&Track>) {
    let title = match track {
        Some(t) if t.title.is_empty() => t.id.as_str(),
        Some(t) => t.title.as_str(),
        None => "Chưa phát bài nào",
    };
    ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate());
    if let Some(t) = track {
        ui.add(egui::Label::new(egui::RichText::new(&t.channel).small().weak()).truncate());
    }
}

fn fmt_time(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([780.0, 560.0])
            .with_min_inner_size([320.0, 120.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Music Player",
        options,
        Box::new(|cc| Ok(Box::new(MusicApp::new(cc)))),
    )
}
