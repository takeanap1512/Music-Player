//! Vector icons painted with egui, so they do not depend on emoji fonts.

use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, Ui};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    Prev,
    Next,
    Shuffle,
    Repeat,
    RepeatOne,
    Up,
    Down,
    Close,
    Plus,
    Expand,
    MiniPlayer,
    Pin,
    Volume,
    Music,
    Cloud,
    Queue,
    Search,
    Mic,
    Gear,
    ChevronLeft,
    ChevronRight,
}

/// Paints `icon` inside the square `rect`. Coordinates are on a 16x16 grid.
fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.0;
    let origin = rect.center() - vec2(8.0, 8.0) * s;
    let p = |x: f32, y: f32| -> Pos2 { origin + vec2(x, y) * s };
    let stroke = Stroke::new(1.5 * s, color);

    let fill = |pts: Vec<Pos2>| {
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    };
    let line = |pts: Vec<Pos2>| {
        painter.add(Shape::line(pts, stroke));
    };
    let bar = |x0: f32, y0: f32, x1: f32, y1: f32| {
        painter.rect_filled(Rect::from_two_pos(p(x0, y0), p(x1, y1)), s, color);
    };
    let arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32| -> Vec<Pos2> {
        (0..=16)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / 16.0) * TAU;
                p(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    };

    match icon {
        Icon::Play => fill(vec![p(4.5, 2.5), p(13.5, 8.0), p(4.5, 13.5)]),
        Icon::Pause => {
            bar(4.0, 3.0, 6.5, 13.0);
            bar(9.5, 3.0, 12.0, 13.0);
        }
        Icon::Prev => {
            bar(3.0, 3.0, 5.0, 13.0);
            fill(vec![p(13.0, 3.0), p(13.0, 13.0), p(5.5, 8.0)]);
        }
        Icon::Next => {
            bar(11.0, 3.0, 13.0, 13.0);
            fill(vec![p(3.0, 3.0), p(10.5, 8.0), p(3.0, 13.0)]);
        }
        Icon::Shuffle => {
            line(vec![p(2.0, 4.5), p(5.0, 4.5), p(10.0, 11.5), p(13.0, 11.5)]);
            line(vec![p(2.0, 11.5), p(5.0, 11.5), p(10.0, 4.5), p(13.0, 4.5)]);
            line(vec![p(11.5, 2.5), p(13.8, 4.5), p(11.5, 6.5)]);
            line(vec![p(11.5, 9.5), p(13.8, 11.5), p(11.5, 13.5)]);
        }
        Icon::Repeat | Icon::RepeatOne => {
            line(vec![p(2.5, 8.0), p(2.5, 4.5), p(13.0, 4.5)]);
            line(vec![p(13.5, 8.0), p(13.5, 11.5), p(3.0, 11.5)]);
            line(vec![p(11.0, 2.2), p(13.5, 4.5), p(11.0, 6.8)]);
            line(vec![p(5.0, 9.2), p(2.5, 11.5), p(5.0, 13.8)]);
            if matches!(icon, Icon::RepeatOne) {
                line(vec![p(7.0, 7.0), p(8.3, 6.3), p(8.3, 10.0)]);
            }
        }
        Icon::Up => line(vec![p(4.0, 10.0), p(8.0, 6.0), p(12.0, 10.0)]),
        Icon::Down => line(vec![p(4.0, 6.0), p(8.0, 10.0), p(12.0, 6.0)]),
        Icon::ChevronLeft => line(vec![p(10.0, 4.0), p(6.0, 8.0), p(10.0, 12.0)]),
        Icon::ChevronRight => line(vec![p(6.0, 4.0), p(10.0, 8.0), p(6.0, 12.0)]),
        Icon::Close => {
            line(vec![p(4.0, 4.0), p(12.0, 12.0)]);
            line(vec![p(12.0, 4.0), p(4.0, 12.0)]);
        }
        Icon::Plus => {
            line(vec![p(8.0, 3.0), p(8.0, 13.0)]);
            line(vec![p(3.0, 8.0), p(13.0, 8.0)]);
        }
        Icon::Expand => {
            line(vec![p(9.0, 3.0), p(13.0, 3.0), p(13.0, 7.0)]);
            line(vec![p(13.0, 3.0), p(9.0, 7.0)]);
            line(vec![p(7.0, 13.0), p(3.0, 13.0), p(3.0, 9.0)]);
            line(vec![p(3.0, 13.0), p(7.0, 9.0)]);
        }
        Icon::MiniPlayer => {
            line(vec![
                p(2.0, 3.0),
                p(14.0, 3.0),
                p(14.0, 13.0),
                p(2.0, 13.0),
                p(2.0, 3.0),
            ]);
            bar(8.0, 8.0, 12.5, 11.5);
        }
        Icon::Pin => {
            bar(5.5, 2.0, 10.5, 8.0);
            line(vec![p(3.5, 9.0), p(12.5, 9.0)]);
            line(vec![p(8.0, 9.0), p(8.0, 14.0)]);
        }
        Icon::Volume => {
            bar(2.0, 6.0, 5.0, 10.0);
            fill(vec![p(4.0, 6.0), p(8.0, 3.0), p(8.0, 13.0), p(4.0, 10.0)]);
            line(arc(8.0, 8.0, 3.0, -0.12, 0.12));
            line(arc(8.0, 8.0, 5.8, -0.12, 0.12));
        }
        Icon::Music => {
            painter.circle_filled(p(5.0, 12.0), 2.4 * s, color);
            line(vec![p(6.8, 12.0), p(6.8, 3.0), p(13.0, 4.5)]);
        }
        Icon::Cloud => {
            painter.circle_filled(p(5.0, 10.0), 3.0 * s, color);
            painter.circle_filled(p(8.8, 7.8), 3.8 * s, color);
            painter.circle_filled(p(12.0, 10.3), 2.7 * s, color);
            bar(5.0, 9.5, 12.0, 13.0);
        }
        Icon::Queue => {
            for y in [4.0, 8.0, 12.0] {
                painter.circle_filled(p(3.0, y), 1.1 * s, color);
                line(vec![p(6.0, y), p(14.0, y)]);
            }
        }
        Icon::Search => {
            painter.circle_stroke(p(7.0, 7.0), 4.2 * s, stroke);
            line(vec![p(10.2, 10.2), p(13.8, 13.8)]);
        }
        Icon::Mic => {
            painter.rect_filled(Rect::from_two_pos(p(5.8, 1.5), p(10.2, 9.5)), 2.2 * s, color);
            line(arc(8.0, 7.5, 4.5, 0.0, 0.5));
            line(vec![p(8.0, 12.0), p(8.0, 14.5)]);
        }
        Icon::Gear => {
            painter.circle_stroke(p(8.0, 8.0), 3.6 * s, stroke);
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                let d = vec2(a.cos(), a.sin());
                let c = pos2(8.0, 8.0);
                let (a0, a1) = (c + d * 4.2, c + d * 6.4);
                line(vec![p(a0.x, a0.y), p(a1.x, a1.y)]);
            }
        }
    }
}

/// A square button showing only an icon. `hint` is the tooltip and accessible name.
pub fn button(ui: &mut Ui, icon: Icon, size: f32, selected: bool, hint: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    if ui.is_rect_visible(rect) {
        let vis = ui.style().interact_selectable(&resp, selected);
        if selected || resp.hovered() || resp.has_focus() {
            ui.painter()
                .rect_filled(rect, vis.corner_radius, vis.weak_bg_fill);
        }
        paint(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(size, size) * 0.56),
            icon,
            vis.fg_stroke.color,
        );
    }
    resp.on_hover_text(hint)
}

/// A sidebar row: icon, plus the label when `expanded`.
pub fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool, expanded: bool) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let vis = ui.style().interact_selectable(&resp, selected);
        if selected || resp.hovered() || resp.has_focus() {
            ui.painter()
                .rect_filled(rect, vis.corner_radius, vis.weak_bg_fill);
        }
        let color = vis.fg_stroke.color;
        let icon_x = if expanded {
            rect.left() + 16.0
        } else {
            rect.center().x
        };
        paint(
            ui.painter(),
            Rect::from_center_size(pos2(icon_x, rect.center().y), vec2(16.0, 16.0)),
            icon,
            color,
        );
        if expanded {
            ui.painter().text(
                pos2(rect.left() + 32.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::TextStyle::Button.resolve(ui.style()),
                color,
            );
        }
    }
    if expanded {
        resp
    } else {
        resp.on_hover_text(label)
    }
}
