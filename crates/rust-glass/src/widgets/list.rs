//! Lists: navigation list, settings rows, sections and tables.

use crate::accessibility::Role;
use crate::animation::{POINTS, Spring, Tuning};
use crate::color::Color;
use crate::context::{Cursor, Sense};
use crate::geometry::{Rect, Vec2, vec2};
use crate::icon::Icon;
use crate::material::Corner;
use crate::text::{TextStyle, Weight};
use crate::ui::Ui;

/// Vertical navigation list with a sliding highlight. Returns true on change.
///
/// A row is selected as soon as the button goes down, as in a sidebar on
/// macOS, and the frame runs again before it is shown, so content drawn
/// before the list already shows the new selection.
pub fn nav_list(ui: &mut Ui, selected: &mut usize, items: &[(Icon, &str)]) -> bool {
    let before = *selected;
    let w = ui.available_width();
    let h = 38.0;
    let id = ui.make_id("nav");
    let old = ui.spacing;
    ui.spacing = 2.0;
    let top = ui.next_pos().y;
    // In points, so the highlight stops where its motion no longer shows.
    let row = h + 2.0;
    let mut spring: Spring = ui.ctx.get(id);
    if spring.step_within(*selected as f32 * row, ui.ctx.tuning(Tuning::new(0.34, 0.78)), ui.ctx.dt, POINTS) {
        ui.ctx.request_repaint();
    }
    ui.ctx.set(id, spring);
    let (y, v) = (spring.value, spring.velocity / row);
    let accent = ui.ctx.theme.accent.lerp(Color::WHITE, 0.35 * ui.surface.darkness());
    // The highlight stretches along its way.
    let s = (v.abs() * 0.9).min(9.0);
    let hl = Rect::from_min_size(vec2(ui.cursor.x, top + y), vec2(w, h)).expand2(vec2(-s * 0.2, s * 0.35));
    let c = ui.surface.strong_fill_color();
    ui.painter().fill(hl, Corner::Capsule, c);
    for (i, (icon, label)) in items.iter().enumerate() {
        let r = ui.allocate_response(vec2(w, h), Sense::Press);
        ui.ctx.focusable(r.id);
        if r.clicked {
            *selected = i;
        }
        if let Some(n) = ui.access(r.id, crate::accessibility::Role::Tab, r.rect) {
            n.label(*label).selected(*selected == i);
        }
        if r.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let hov = ui.ctx.animate_bool(r.id.with("h"), r.hovered && i != *selected, Tuning::SNAP);
        let on = ui.ctx.animate_bool(r.id.with("on"), i == *selected, Tuning::SNAP);
        let weight = if i == *selected { Weight::Semibold } else { Weight::Medium };
        let st = TextStyle::new(ui.ctx.theme.body_size).weight(weight);
        let l = ui.layout_text(label, &st);
        let (f, t) = (ui.surface.fill_color(), ui.surface.text_color());
        let mut p = ui.painter();
        p.fill(r.rect, Corner::Capsule, f.fade(hov * 0.7));
        p.icon(vec2(r.rect.min.x + 22.0, r.rect.center().y), 18.0, *icon, t.lerp(accent, on));
        p.text(vec2(r.rect.min.x + 42.0, r.rect.center().y - l.size.y * 0.5), &l, t);
        ui.focus_ring(r.id, r.rect, Corner::Capsule);
    }
    ui.spacing = old;
    let changed = before != *selected;
    if changed {
        ui.ctx.request_relayout();
    }
    changed
}

/// Groups the widgets added in `f` on a card that starts with `title`.
///
/// The title is inside the card, so it stays readable over any wallpaper.
pub fn section(ui: &mut Ui, title: &str, f: impl FnOnce(&mut Ui)) {
    ui.card(|ui| {
        let style = TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(Weight::Semibold);
        let color = ui.surface.text_color();
        ui.styled_text(title, style, color);
        f(ui);
    });
}

/// A table with a header row. Columns share the width equally.
pub fn table(ui: &mut Ui, header: &[&str], rows: &[Vec<String>]) {
    let n = header.len().max(1);
    let w = ui.available_width() / n as f32;
    let (tc, sc, sep) = (ui.surface.text_color(), ui.surface.secondary_color(), ui.surface.separator_color());
    let hs = TextStyle::new(12.0).weight(Weight::Semibold);
    let bs = TextStyle::new(ui.ctx.theme.body_size);
    let total = ui.available_width();
    let old = ui.spacing;
    ui.spacing = 0.0;
    let line = |ui: &mut Ui, cells: &[&str], st: &TextStyle, c: Color, h: f32, i: usize| {
        let r = ui.allocate_response(vec2(total, h), Sense::Hover);
        let hov = ui.ctx.animate_bool(r.id, r.hovered && i > 0, Tuning::SNAP);
        let ls: Vec<_> = cells.iter().map(|t| ui.layout_text(t, st)).collect();
        let f = ui.surface.fill_color();
        let mut p = ui.painter();
        p.fill(r.rect.expand2(vec2(8.0, 0.0)), 8.0, f.fade(hov * 0.8));
        for (k, l) in ls.iter().enumerate() {
            p.text(vec2(r.rect.min.x + w * k as f32, r.rect.center().y - l.size.y * 0.5), l, c);
        }
        p.fill(
            Rect { min: vec2(r.rect.min.x, r.rect.max.y - 0.5), max: vec2(r.rect.max.x, r.rect.max.y + 0.5) },
            0.0,
            sep,
        );
    };
    line(ui, header, &hs, sc, 28.0, 0);
    for (i, r) in rows.iter().enumerate() {
        let cells: Vec<&str> = r.iter().map(String::as_str).collect();
        line(ui, &cells, &bs, tc, 34.0, i + 1);
    }
    ui.spacing = old;
}

/// A row of a settings list: an optional colored icon, a title, and controls
/// at the trailing end. Screen readers name the trailing controls after the
/// title.
pub struct SettingsRow<'a> {
    icon: Option<(Icon, Color)>,
    title: &'a str,
    subtitle: Option<&'a str>,
}

impl<'a> SettingsRow<'a> {
    /// Creates a row with a title.
    pub fn new(title: &'a str) -> Self {
        Self { icon: None, title, subtitle: None }
    }
    /// Shows a secondary description line beneath the title.
    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        if !subtitle.is_empty() {
            self.subtitle = Some(subtitle);
        }
        self
    }
    /// Shows `icon` in white on a rounded square of `color` before the title.
    pub fn icon(mut self, icon: Icon, color: Color) -> Self {
        self.icon = Some((icon, color));
        self
    }

    /// Shows the row. `trailing` draws the controls at its end.
    pub fn show(self, ui: &mut Ui, trailing: impl FnOnce(&mut Ui)) {
        let w = ui.available_width();
        // Key by title so inserting/hiding conditional rows (e.g. Wallpaper / PIN) NEVER
        // causes a Toggle's 60pt cached width to leak onto a Segmented control row!
        let id = ui.make_id(self.title);
        let _ = ui.next_id();
        #[derive(Clone, Copy, Default)]
        struct W(f32);
        let prev: Option<W> = ui.ctx.try_get(id);
        let first_frame = prev.is_none();
        if first_frame {
            ui.ctx.request_relayout();
        }
        let max_trail = (w - 160.0).max(120.0);
        let tw = prev.map_or(360.0, |w| w.0).min(max_trail);
        let icon_pad = if self.icon.is_some() { 40.0 } else { 0.0 };
        let max_text_w = (w - icon_pad - tw - 20.0).max(120.0);

        let st = TextStyle::new(ui.ctx.theme.body_size)
            .weight(Weight::Medium)
            .wrap(max_text_w);
        let l = ui.layout_text(self.title, &st);
        let sub_layout = self
            .subtitle
            .map(|s| ui.layout_text(s, &TextStyle::new(11.5).wrap(max_text_w)));

        let content_h = if let Some(sub) = &sub_layout {
            l.size.y + 3.0 + sub.size.y
        } else {
            l.size.y
        };
        let min_h = if self.subtitle.is_some() { 50.0 } else { 40.0 };
        let row_h = (content_h + 14.0).max(min_h);

        let r = ui.allocate(vec2(w, row_h));
        let c = ui.surface.text_color();
        let sc = ui.surface.secondary_color();
        let mut x = r.min.x;
        let accent_icons = ui.ctx.theme.accent_settings_icons;
        let theme_accent = ui.ctx.theme.accent;
        let mut p = ui.painter();
        if let Some((i, default_bg)) = self.icon {
            let bg = if accent_icons {
                theme_accent
            } else {
                default_bg
            };
            let b = Rect::from_center_size(vec2(x + 14.0, r.center().y), Vec2::splat(28.0));
            p.gradient(b, 8.0, bg.lerp(Color::WHITE, 0.14), bg, vec2(0.0, 1.0));
            p.icon(b.center(), 17.0, i, Color::WHITE);
            x += 40.0;
        }
        if let Some(sub) = &sub_layout {
            let top = r.center().y - content_h * 0.5;
            p.text(vec2(x, top), &l, c);
            p.text(vec2(x, top + l.size.y + 3.0), sub, sc);
        } else {
            p.text(vec2(x, r.center().y - l.size.y * 0.5), &l, c);
        }
        if let Some(n) = ui.access(id.with("title"), Role::Label, r) {
            n.label(self.title);
        }
        // Always give trailing its remembered width (or generous 340pt on frame 1) flush right.
        let tr = Rect {
            min: vec2((r.max.x - tw).max(r.min.x + icon_pad + 120.0), r.min.y),
            max: r.max,
        };
        let from = ui.ctx.access_nodes().len();
        let (_, used) = ui.row_sized(id, tr, trailing);
        ui.ctx.access_label_since(from, self.title);
        if (used.x - tw).abs() > 1.0 {
            ui.ctx.request_relayout();
        }
        ui.ctx.set(id, W(used.x));
    }
}
