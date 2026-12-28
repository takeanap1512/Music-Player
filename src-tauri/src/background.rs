//! What changes while the window is minimized: playback carries on, the page
//! stops being drawn, and WebView2 is asked to give memory back.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{WebviewWindow, WindowEvent};

pub fn watch(window: &WebviewWindow) {
    let handle = window.clone();
    let minimized = AtomicBool::new(false);
    window.on_window_event(move |event| {
        // Minimizing and restoring both arrive as a resize.
        if let WindowEvent::Resized(_) = event {
            let now = handle.is_minimized().unwrap_or(false);
            if minimized.swap(now, Ordering::Relaxed) != now {
                set_hidden(&handle, now);
            }
        }
    });
}

#[cfg(windows)]
fn set_hidden(window: &WebviewWindow, hidden: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;

    // These are hints. An older WebView2 runtime refuses them and nothing else changes.
    let _ = window.with_webview(move |webview| unsafe {
        let controller = webview.controller();
        let _ = controller.SetIsVisible(!hidden);
        let core = controller
            .CoreWebView2()
            .and_then(|core| core.cast::<ICoreWebView2_19>());
        if let Ok(core) = core {
            let _ = core.SetMemoryUsageTargetLevel(if hidden {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            });
        }
    });
}

#[cfg(not(windows))]
fn set_hidden(_window: &WebviewWindow, _hidden: bool) {}
