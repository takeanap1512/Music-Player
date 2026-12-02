use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub enum TrayAction {
    TogglePlay,
    Next,
    Prev,
    ToggleShow,
    Quit,
}

pub struct TrayController {
    _tray: TrayIcon,
    id_toggle_play: MenuId,
    id_next: MenuId,
    id_prev: MenuId,
    id_show: MenuId,
    id_quit: MenuId,
}

impl TrayController {
    pub fn new() -> Option<Self> {
        let menu = Menu::new();
        let play_pause = MenuItem::new("Phát / Tạm dừng", true, None);
        let next = MenuItem::new("Bài tiếp theo", true, None);
        let prev = MenuItem::new("Bài trước", true, None);
        let show = MenuItem::new("Hiện cửa sổ", true, None);
        let quit = MenuItem::new("Thoát", true, None);

        let id_toggle_play = play_pause.id().clone();
        let id_next = next.id().clone();
        let id_prev = prev.id().clone();
        let id_show = show.id().clone();
        let id_quit = quit.id().clone();

        let _ = menu.append(&play_pause);
        let _ = menu.append(&next);
        let _ = menu.append(&prev);
        let _ = menu.append(&show);
        let _ = menu.append(&quit);

        // 16x16 solid amber circle-ish icon in RGBA
        let mut rgba = Vec::with_capacity(16 * 16 * 4);
        for y in 0..16 {
            for x in 0..16 {
                let dx = x as f32 - 7.5;
                let dy = y as f32 - 7.5;
                if dx * dx + dy * dy <= 49.0 {
                    rgba.extend_from_slice(&[232, 163, 61, 255]);
                } else {
                    rgba.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        let icon = Icon::from_rgba(rgba, 16, 16).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Music Player")
            .with_icon(icon)
            .build()
            .ok()?;

        Some(Self {
            _tray: tray,
            id_toggle_play,
            id_next,
            id_prev,
            id_show,
            id_quit,
        })
    }

    pub fn poll(&self) -> Option<TrayAction> {
        let ev = MenuEvent::receiver().try_recv().ok()?;
        if ev.id == self.id_toggle_play {
            Some(TrayAction::TogglePlay)
        } else if ev.id == self.id_next {
            Some(TrayAction::Next)
        } else if ev.id == self.id_prev {
            Some(TrayAction::Prev)
        } else if ev.id == self.id_show {
            Some(TrayAction::ToggleShow)
        } else if ev.id == self.id_quit {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }
}
