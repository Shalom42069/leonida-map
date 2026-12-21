//! Drawing of the map layer and the thumb-zone interface. Everything interactive sits in the
//! lower part of the screen: a dock, and sheets or a detail card that take its place.

use crate::app::{Action, App, Selection, Sheet, WHEEL_RADIUS_DP};
use crate::data::{Category, KINDS, TYPES};
use crate::declutter::{cell_size, declutter};
use crate::draw::{alpha, opaque, Color, Draw};
use crate::geom::Rect;
use crate::i18n::LANGUAGES;
use crate::icons;

const PANEL: Color = 0x0d222df5;
const RAISED: Color = 0x1d3c4bff;
const TEXT: Color = 0xf4ecd8ff;
const MUTED: Color = 0x9db4beff;
const ACCENT: Color = 0xff5c8aff;
const GOLD: Color = 0xffc857ff;
const GREEN: Color = 0x4fd39aff;
const WHITE: Color = 0xffffffff;
const INK: Color = 0x0a1a22ff;

/// A sheet's body: draws into the column `area` (x, top y, width) and returns the height it used.
type Body = fn(&mut App, &mut Draw, Rect) -> f32;

impl App {
    pub(crate) fn draw(&mut self, draw: &mut Draw) {
        self.markers(draw);
        // A dark strip keeps the status bar icons legible over the bright map; the credit sits below it.
        draw.rect(Rect::new(0.0, 0.0, self.size.0, self.insets.0), 0.0, alpha(INK, 0.55));
        let credit = self.strings().credit;
        let size = self.dp(10.5);
        let pill = Rect::new(self.dp(8.0), self.insets.0 + self.dp(6.0), draw.font.width(credit, size) + self.dp(14.0), self.dp(20.0));
        draw.rect(pill, pill.h / 2.0, alpha(INK, 0.6));
        draw.text((pill.x + self.dp(7.0), pill.y + pill.h / 2.0), 0.0, size, TEXT, credit);

        if self.wheel.is_some() {
            self.wheel(draw);
        } else {
            match (self.sheet, self.selection) {
                (Sheet::Search, _) => self.panel(draw, Self::search_body),
                (Sheet::Filters, _) => self.panel(draw, Self::filters_body),
                (Sheet::Mine, _) => self.panel(draw, Self::mine_body),
                (Sheet::More, _) => self.panel(draw, Self::more_body),
                (Sheet::Note, _) => self.panel(draw, Self::note_body),
                (Sheet::None, Selection::Place(_)) => self.panel(draw, Self::place_body),
                (Sheet::None, Selection::Marker(_)) => self.panel(draw, Self::marker_body),
                (Sheet::None, Selection::None) => self.dock(draw),
            }
        }
        if let Some((text, _)) = self.toast.clone() {
            let size = self.dp(14.0);
            let lines = draw.font.wrap(&text, size, self.size.0 - self.dp(64.0));
            let rect = Rect::new(self.dp(16.0), self.insets.0 + self.dp(34.0), self.size.0 - self.dp(32.0), self.dp(20.0) + lines.len() as f32 * size * 1.4);
            draw.rect(rect, self.dp(14.0), INK);
            for (i, line) in lines.iter().enumerate() {
                draw.text((rect.x + self.dp(16.0), rect.y + self.dp(10.0) + (i as f32 + 0.5) * size * 1.4), 0.0, size, TEXT, line);
            }
        }
    }

    // ---- map layer -------------------------------------------------------------------------

    fn markers(&mut self, draw: &mut Draw) {
        let margin = self.dp(40.0);
        let (west, north) = self.camera.to_world((-margin, -margin));
        let (east, south) = self.camera.to_world((self.size.0 + margin, self.size.1 + margin));
        let selected = if let Selection::Place(i) = self.selection { Some(i) } else { None };
        let (filters, favorites_only) = (self.data.filters, self.data.favorites_only);

        let candidates = self.places.iter().enumerate().filter(|(i, p)| {
            let wanted = p.types & filters != 0 && (!favorites_only || self.is_favorite[*i]);
            p.x >= west && p.x <= east && p.y >= south && p.y <= north && (wanted || selected == Some(*i))
        });
        let ranked = candidates.map(|(i, p)| {
            let boost = if selected == Some(i) { 100 } else if self.is_favorite[i] { 50 } else { 0 };
            (i, p.x, p.y, p.rank as u32 + boost)
        });
        let cell = cell_size(self.camera.zoom, self.dp(52.0));
        let shown = declutter(ranked, cell, self.dp(31.0) / self.camera.zoom);
        // The type a marker is drawn as: its first type that passes the filters.
        let face = |types: u32| -> &'static Category {
            let visible = if types & filters != 0 { types & filters } else { types };
            &TYPES[visible.trailing_zeros() as usize]
        };

        for &i in &shown.dots {
            let p = &self.places[i];
            let at = self.camera.to_screen(p.x, p.y);
            draw.circle(at, self.dp(4.3), alpha(INK, 0.6));
            draw.circle(at, self.dp(3.1), opaque(face(p.types).color));
            self.picks.push((at, self.dp(4.0), Selection::Place(i)));
        }
        let mut labels: Vec<Rect> = Vec::new();
        // Selected last, so it is on top and its label wins.
        let mut order = shown.icons;
        order.sort_by_key(|i| selected == Some(*i));
        for &i in order.iter().rev() {
            if cell > 128.0 && selected != Some(i) {
                break; // labels only when zoomed in; the selected place always gets one
            }
            let p = &self.places[i];
            let at = self.camera.to_screen(p.x, p.y);
            let size = self.dp(12.5);
            let name = draw.font.fit(if p.name.is_empty() { self.strings().unnamed } else { p.name }, size, self.dp(130.0));
            let width = draw.font.width(&name, size);
            let rect = Rect::new(at.0 - width / 2.0, at.1 + self.dp(17.0), width, size * 1.2);
            if p.name.is_empty() && selected != Some(i) || labels.iter().any(|l| l.intersects(&rect)) {
                continue;
            }
            draw.outlined((at.0, rect.y + rect.h / 2.0), 0.5, size, INK, alpha(WHITE, 0.92), &name);
            labels.push(rect);
        }
        for &i in &order {
            let p = &self.places[i];
            let at = self.camera.to_screen(p.x, p.y);
            let (radius, ring, ring_color) = match (selected == Some(i), self.is_favorite[i]) {
                (true, _) => (self.dp(16.0), self.dp(3.5), ACCENT),
                (false, true) => (self.dp(13.0), self.dp(2.8), GOLD),
                (false, false) => (self.dp(13.0), self.dp(1.6), WHITE),
            };
            let category = face(p.types);
            draw.circle(at, radius + ring, ring_color);
            draw.circle(at, radius, opaque(category.color));
            draw.icon(at, radius * 1.3, WHITE, category.icon);
            self.picks.push((at, radius, Selection::Place(i)));
        }

        for (i, m) in self.data.markers.iter().enumerate() {
            let is_selected = self.selection == Selection::Marker(i);
            if m.found && self.data.hide_found && !is_selected {
                continue;
            }
            let at = self.camera.to_screen(m.x, m.y);
            let half = self.dp(if is_selected { 16.0 } else { 13.0 });
            let square = Rect::new(at.0 - half, at.1 - half, 2.0 * half, 2.0 * half);
            draw.rect(square.inset(-self.dp(2.2)), self.dp(9.5), if is_selected { ACCENT } else { WHITE });
            draw.rect(square, self.dp(7.5), if m.found { 0x55666eff } else { opaque(KINDS[m.kind].color) });
            draw.icon(at, half * 1.35, WHITE, KINDS[m.kind].icon);
            if m.found {
                let badge = (at.0 + half, at.1 - half);
                draw.circle(badge, self.dp(7.5), GREEN);
                draw.icon(badge, self.dp(11.0), INK, icons::CHECK);
            }
            self.picks.push((at, half, Selection::Marker(i)));
        }
    }

    // ---- kind wheel ------------------------------------------------------------------------

    fn wheel(&mut self, draw: &mut Draw) {
        let s = self.strings();
        let wheel = self.wheel.as_ref().expect("wheel is open");
        let (center, hover, sticky) = (wheel.center, wheel.hover, wheel.sticky);
        let radius = self.dp(WHEEL_RADIUS_DP);
        draw.rect(Rect::new(0.0, 0.0, self.size.0, self.size.1), 0.0, alpha(INK, 0.45));
        draw.circle(center, radius + self.dp(36.0), PANEL);
        if let Some((x, y)) = wheel.target {
            // Where the marker will land.
            let at = self.camera.to_screen(x, y);
            draw.circle(at, self.dp(7.0), WHITE);
            draw.circle(at, self.dp(4.5), ACCENT);
        }
        for (k, kind) in KINDS.iter().enumerate() {
            let angle = k as f32 / KINDS.len() as f32 * std::f32::consts::TAU;
            let at = (center.0 + radius * angle.sin(), center.1 - radius * angle.cos());
            let r = self.dp(if hover == Some(k) { 30.0 } else { 24.0 });
            draw.circle(at, r + self.dp(2.0), if hover == Some(k) { WHITE } else { alpha(WHITE, 0.35) });
            draw.circle(at, r, opaque(kind.color));
            draw.icon(at, r * 1.25, WHITE, kind.icon);
        }
        // The caption sits above the wheel, or below it when there is no room, clear of the finger.
        let above = center.1 - radius - self.dp(64.0);
        let y = if above > self.dp(40.0) { above } else { center.1 + radius + self.dp(64.0) };
        let title = hover.map_or(s.pick_kind, |k| KINDS[k].name[self.lang()]);
        let width = draw.font.width(title, self.dp(18.0)).max(draw.font.width(s.cancel, self.dp(12.0))) + self.dp(28.0);
        draw.rect(Rect::new(center.0 - width / 2.0, y - self.dp(26.0), width, self.dp(52.0)), self.dp(16.0), INK);
        draw.text((center.0, y - self.dp(8.0)), 0.5, self.dp(18.0), TEXT, title);
        draw.text((center.0, y + self.dp(13.0)), 0.5, self.dp(12.0), MUTED, if sticky { s.pick_kind } else { s.cancel });
    }

    // ---- frames and widgets ----------------------------------------------------------------

    fn dock(&mut self, draw: &mut Draw) {
        let s = self.strings();
        let slot = self.dp(70.0).min((self.size.0 - self.dp(16.0)) / 5.0);
        let rect = Rect::new((self.size.0 - 5.0 * slot) / 2.0, self.size.1 - self.insets.1 - self.dp(76.0), 5.0 * slot, self.dp(64.0));
        draw.rect(rect, rect.h / 2.0, PANEL);
        self.panels.push(rect);
        let items = [
            (icons::MAGNIFY, s.search, Action::Open(Sheet::Search)),
            (icons::TUNE, s.filters, Action::Open(Sheet::Filters)),
            (icons::PLUS, "", Action::AddMarker),
            (icons::TROPHY, s.mine, Action::Open(Sheet::Mine)),
            (icons::DOTS, s.more, Action::Open(Sheet::More)),
        ];
        for (i, (icon, label, action)) in items.into_iter().enumerate() {
            let cell = Rect::new(rect.x + i as f32 * slot, rect.y, slot, rect.h);
            let (cx, cy) = cell.center();
            if label.is_empty() {
                draw.circle((cx, cy), self.dp(24.0), ACCENT);
                draw.icon((cx, cy), self.dp(30.0), WHITE, icon);
            } else {
                draw.icon((cx, cy - self.dp(8.0)), self.dp(25.0), TEXT, icon);
                draw.text((cx, cy + self.dp(16.0)), 0.5, self.dp(11.5), MUTED, label);
            }
            self.hits.push((cell, action));
        }
    }

    /// A bottom sheet sized to its content, scrolling when that exceeds 70 % of the usable height.
    fn panel(&mut self, draw: &mut Draw, body: Body) {
        let (margin, pad) = (self.dp(8.0), self.dp(14.0));
        let width = self.size.0 - 2.0 * margin;
        // Dry run to measure the content; its controls must not stay tappable.
        let content = body(self, &mut Draw::new(draw.font), Rect::new(0.0, 0.0, width - 2.0 * pad, 0.0)) + 2.0 * pad;
        self.hits.clear();
        let height = content.min((self.size.1 - self.insets.0 - self.insets.1) * 0.7);
        let rect = Rect::new(margin, self.size.1 - self.insets.1 - margin - height, width, height);
        self.scroll_max = content - height;
        self.scroll = self.scroll.clamp(0.0, self.scroll_max);
        draw.rect(rect, self.dp(22.0), PANEL);
        draw.clip(Some(Rect::new(rect.x, rect.y + self.dp(6.0), rect.w, rect.h - self.dp(12.0))));
        body(self, draw, Rect::new(rect.x + pad, rect.y + pad - self.scroll, width - 2.0 * pad, 0.0));
        draw.clip(None);
        self.panels.push(rect);
    }

    /// Heading with the sheet's close button. Returns the height used.
    fn heading(&mut self, draw: &mut Draw, area: Rect, title: &str) -> f32 {
        let h = self.dp(36.0);
        draw.text((area.x, area.y + h / 2.0), 0.0, self.dp(20.0), TEXT, title);
        let close = Rect::new(area.x + area.w - h, area.y, h, h);
        draw.circle(close.center(), h / 2.0, RAISED);
        draw.icon(close.center(), self.dp(20.0), TEXT, icons::CLOSE);
        self.hits.push((close.inset(-self.dp(6.0)), Action::Close));
        h + self.dp(10.0)
    }

    fn button(&mut self, draw: &mut Draw, rect: Rect, icon: char, label: &str, fill: Color, action: Action) {
        draw.rect(rect, self.dp(13.0), fill);
        let size = self.dp(14.5);
        let ink = if fill == RAISED { TEXT } else { WHITE };
        let label = draw.font.fit(label, size, rect.w - self.dp(44.0));
        let width = self.dp(26.0) + draw.font.width(&label, size);
        let x = rect.x + (rect.w - width) / 2.0;
        draw.icon((x + self.dp(10.0), rect.y + rect.h / 2.0), self.dp(20.0), ink, icon);
        draw.text((x + self.dp(26.0), rect.y + rect.h / 2.0), 0.0, size, ink, &label);
        self.hits.push((rect, action));
    }

    /// A row of equally wide buttons. Returns the height used.
    fn buttons(&mut self, draw: &mut Draw, area: Rect, y: f32, items: &[(char, &str, Color, Action)]) -> f32 {
        let (gap, h) = (self.dp(8.0), self.dp(46.0));
        let w = (area.w - gap * (items.len() - 1) as f32) / items.len() as f32;
        for (i, &(icon, label, fill, action)) in items.iter().enumerate() {
            self.button(draw, Rect::new(area.x + i as f32 * (w + gap), y, w, h), icon, label, fill, action);
        }
        h + gap
    }

    /// Wrapped text block. Returns the height used.
    fn paragraph(&self, draw: &mut Draw, area: Rect, y: f32, size_dp: f32, color: Color, text: &str) -> f32 {
        let size = self.dp(size_dp);
        let lines = draw.font.wrap(text, size, area.w);
        for (i, line) in lines.iter().enumerate() {
            draw.text((area.x, y + (i as f32 + 0.5) * size * 1.35), 0.0, size, color, line);
        }
        lines.len() as f32 * size * 1.35 + self.dp(6.0)
    }

    /// Labelled paragraph ("Clue: ..."); nothing when the text is empty.
    fn fact(&self, draw: &mut Draw, area: Rect, y: f32, label: &str, text: &str) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let label_h = self.paragraph(draw, area, y, 11.5, MUTED, label) - self.dp(4.0);
        label_h + self.paragraph(draw, area, y + label_h, 14.5, TEXT, text) + self.dp(4.0)
    }

    fn category_badge(&self, draw: &mut Draw, at: (f32, f32), category: &Category, square: bool) {
        let r = self.dp(18.0);
        draw.rect(Rect::new(at.0 - r, at.1 - r, 2.0 * r, 2.0 * r), if square { self.dp(9.0) } else { r }, opaque(category.color));
        draw.icon(at, r * 1.3, WHITE, category.icon);
    }

    /// The in-app keyboard: no IME round trip, always in the thumb zone. Returns the height used.
    fn keyboard(&mut self, draw: &mut Draw, area: Rect, y: f32) -> f32 {
        let rows = self.strings().keyboard;
        let (gap, h) = (self.dp(4.0), self.dp(42.0));
        let columns = rows.iter().map(|r| r.chars().count()).max().unwrap_or(1) as f32;
        let w = (area.w + gap) / columns - gap;
        let mut key = |app: &mut App, rect: Rect, label: Option<char>, icon: Option<char>, fill: Color, action: Action| {
            draw.rect(rect, app.dp(9.0), fill);
            if let Some(c) = label {
                draw.text(rect.center(), 0.5, app.dp(19.0), TEXT, c.encode_utf8(&mut [0; 4]));
            }
            if let Some(icon) = icon {
                draw.icon(rect.center(), app.dp(22.0), TEXT, icon);
            }
            app.hits.push((rect.inset(-gap / 2.0), action));
        };
        for (r, row) in rows.iter().enumerate() {
            let count = row.chars().count() as f32;
            let x0 = area.x + (area.w - count * (w + gap) + gap) / 2.0;
            for (i, c) in row.chars().enumerate() {
                let rect = Rect::new(x0 + i as f32 * (w + gap), y + r as f32 * (h + gap), w, h);
                match c {
                    '&' => key(self, rect, None, Some(icons::BACKSPACE), INK, Action::Backspace),
                    c => key(self, rect, Some(c), None, RAISED, Action::Key(c)),
                }
            }
        }
        let y = y + rows.len() as f32 * (h + gap);
        let side = 2.0 * w + gap;
        key(self, Rect::new(area.x, y, w, h), Some('-'), None, RAISED, Action::Key('-'));
        key(self, Rect::new(area.x + w + gap, y, w, h), Some('.'), None, RAISED, Action::Key('.'));
        key(self, Rect::new(area.x + side + gap, y, area.w - 2.0 * (side + gap), h), None, None, RAISED, Action::Key(' '));
        key(self, Rect::new(area.x + area.w - side, y, side, h), None, Some(icons::CHECK), ACCENT, Action::Enter);
        (rows.len() + 1) as f32 * (h + gap)
    }

    /// The text being typed, with its hint and a close button. Returns the height used.
    fn input_field(&mut self, draw: &mut Draw, area: Rect, y: f32, hint: &str) -> f32 {
        let h = self.dp(46.0);
        let field = Rect::new(area.x, y, area.w - h - self.dp(8.0), h);
        draw.rect(field, self.dp(13.0), RAISED);
        let (size, x) = (self.dp(17.0), field.x + self.dp(14.0));
        if self.input.is_empty() {
            draw.text((x, y + h / 2.0), 0.0, size, MUTED, hint);
        }
        // Long input keeps its end, where the typing happens, in view.
        let mut shown = self.input.as_str();
        while draw.font.width(shown, size) > field.w - self.dp(34.0) {
            shown = &shown[shown.chars().next().map_or(0, char::len_utf8)..];
        }
        draw.text((x, y + h / 2.0), 0.0, size, TEXT, shown);
        let caret = x + draw.font.width(shown, size) + self.dp(2.0);
        draw.rect(Rect::new(caret, y + h * 0.25, self.dp(2.0), h * 0.5), 0.0, ACCENT);
        let close = Rect::new(area.x + area.w - h, y, h, h);
        draw.circle(close.center(), h / 2.0, RAISED);
        draw.icon(close.center(), self.dp(20.0), TEXT, icons::CLOSE);
        self.hits.push((close, Action::Close));
        h + self.dp(10.0)
    }

    // ---- sheet bodies ----------------------------------------------------------------------

    fn search_body(&mut self, draw: &mut Draw, area: Rect) -> f32 {
        let s = self.strings();
        let row = self.dp(48.0);
        let mut y = area.y;
        if self.results.is_empty() && !self.input.trim().is_empty() {
            draw.text((area.x, y + row / 2.0), 0.0, self.dp(15.0), MUTED, s.no_results);
            y += row;
        }
        // Best match last: it ends up right above the keyboard, nearest to the thumb.
        for &i in self.results.clone().iter().rev() {
            let p = &self.places[i];
            self.category_badge(draw, (area.x + self.dp(18.0), y + row / 2.0), &TYPES[p.first_type()], false);
            let x = area.x + self.dp(46.0);
            let name = if p.name.is_empty() { s.unnamed } else { p.name };
            draw.text((x, y + row * 0.3), 0.0, self.dp(15.5), TEXT, &draw.font.fit(name, self.dp(15.5), area.w - self.dp(46.0)));
            let detail = if p.has_position() { p.region.to_string() } else { format!("{} · {}", p.region, s.no_position) };
            draw.text((x, y + row * 0.72), 0.0, self.dp(12.0), MUTED, &draw.font.fit(&detail, self.dp(12.0), area.w - self.dp(46.0)));
            self.hits.push((Rect::new(area.x, y, area.w, row), Action::Result(i)));
            y += row;
        }
        y += self.input_field(draw, area, y + self.dp(4.0), s.search_hint) + self.dp(4.0);
        y += self.keyboard(draw, area, y);
        y - area.y
    }

    fn note_body(&mut self, draw: &mut Draw, area: Rect) -> f32 {
        let field = self.input_field(draw, area, area.y, self.strings().note_hint);
        field + self.keyboard(draw, area, area.y + field)
    }

    fn filters_body(&mut self, draw: &mut Draw, area: Rect) -> f32 {
        let s = self.strings();
        let mut y = area.y + self.heading(draw, area, s.filters);
        let all_on = self.data.filters == (1 << TYPES.len()) - 1;
        let favorites = if self.data.favorites_only { GOLD & 0xb0b0b0ff } else { RAISED };
        y += self.buttons(draw, area, y, &[
            (icons::CHECK, s.all, if all_on { ACCENT } else { RAISED }, Action::AllTypes(true)),
            (icons::CLOSE, s.none, if self.data.filters == 0 { ACCENT } else { RAISED }, Action::AllTypes(false)),
        ]);
        y += self.buttons(draw, area, y, &[(icons::STAR, s.favorites_only, favorites, Action::FavoritesOnly)]);
        let (gap, h) = (self.dp(6.0), self.dp(40.0));
        let w = (area.w - gap) / 2.0;
        for (t, category) in TYPES.iter().enumerate() {
            let rect = Rect::new(area.x + (t % 2) as f32 * (w + gap), y + (t / 2) as f32 * (h + gap), w, h);
            let on = self.data.filters >> t & 1 == 1;
            draw.rect(rect, self.dp(12.0), if on { RAISED } else { alpha(RAISED, 0.35) });
            let badge = (rect.x + self.dp(20.0), rect.y + h / 2.0);
            draw.circle(badge, self.dp(13.0), if on { opaque(category.color) } else { 0x3a4d57ff });
            draw.icon(badge, self.dp(17.0), if on { WHITE } else { MUTED }, category.icon);
            let count = self.type_counts[t].to_string();
            let (size, small) = (self.dp(14.0), self.dp(11.5));
            let room = rect.w - self.dp(48.0) - draw.font.width(&count, small);
            draw.text((rect.x + self.dp(39.0), rect.y + h / 2.0), 0.0, size, if on { TEXT } else { MUTED }, &draw.font.fit(category.name[self.lang()], size, room));
            draw.text((rect.x + rect.w - self.dp(8.0), rect.y + h / 2.0), 1.0, small, MUTED, &count);
            self.hits.push((rect, Action::ToggleType(t)));
        }
        y + TYPES.len().div_ceil(2) as f32 * (h + gap) - area.y
    }

    fn mine_body(&mut self, draw: &mut Draw, area: Rect) -> f32 {
        let s = self.strings();
        let mut y = area.y + self.heading(draw, area, s.mine);
        y += self.paragraph(draw, area, y, 12.5, MUTED, s.mine_hint) + self.dp(4.0);
        let h = self.dp(44.0);
        for (k, kind) in KINDS.iter().enumerate() {
            let (found, total) = self.data.progress(k);
            self.category_badge(draw, (area.x + self.dp(18.0), y + h / 2.0), kind, true);
            let x = area.x + self.dp(48.0);
            let color = if total == 0 { MUTED } else { TEXT };
            draw.text((x, y + h * 0.32), 0.0, self.dp(15.0), color, kind.name[self.lang()]);
            draw.text((area.x + area.w, y + h * 0.32), 1.0, self.dp(15.0), color, &format!("{found}/{total}"));
            let bar = Rect::new(x, y + h * 0.68, area.w - self.dp(48.0), self.dp(5.0));
            draw.rect(bar, bar.h / 2.0, RAISED);
            if found > 0 {
                let done = Rect::new(bar.x, bar.y, bar.w * found as f32 / total as f32, bar.h);
                draw.rect(done, bar.h / 2.0, if found == total { GREEN } else { opaque(kind.color) });
            }
            self.hits.push((Rect::new(area.x, y, area.w, h), Action::NextOpen(k)));
            y += h + self.dp(4.0);
        }
        let hide = if self.data.hide_found { ACCENT } else { RAISED };
        y += self.dp(4.0);
        y += self.buttons(draw, area, y, &[(icons::EYE_OFF, s.hide_found, hide, Action::HideFound)]);
        y - area.y
    }

    fn more_body(&mut self, draw: &mut Draw, area: Rect) -> f32 {
        let s = self.strings();
        let mut y = area.y + self.heading(draw, area, s.more);
        let language = |l: usize| (icons::TRANSLATE, LANGUAGES[l], if self.lang() == l { ACCENT } else { RAISED }, Action::Language(l));
        y += self.buttons(draw, area, y, &[language(1), language(0)]);
        y += self.buttons(draw, area, y, &[(icons::CROSSHAIRS, s.reset_view, RAISED, Action::ResetView)]);
        y += self.buttons(draw, area, y, &[(icons::EXPORT, s.export, RAISED, Action::Export), (icons::IMPORT, s.import, RAISED, Action::Import)]);
        y += self.dp(6.0);
        draw.icon((area.x + self.dp(9.0), y + self.dp(11.0)), self.dp(18.0), MUTED, icons::INFO);
        draw.text((area.x + self.dp(24.0), y + self.dp(11.0)), 0.0, self.dp(14.0), MUTED, &format!("{} · Leonida B {}", s.about, env!("CARGO_PKG_VERSION")));
        y += self.dp(28.0);
        y += self.paragraph(draw, area, y, 13.0, TEXT, s.attribution);
        y += self.paragraph(draw, area, y, 12.0, MUTED, s.licenses);
        y - area.y
    }

    fn place_body(&mut self, draw: &mut Draw, area: Rect) -> f32 {
        let s = self.strings();
        let Selection::Place(index) = self.selection else { return 0.0 };
        let p = &self.places[index];
        let lang = self.lang();
        let types = TYPES.iter().enumerate().filter(|(t, _)| p.types >> t & 1 == 1).map(|(_, t)| t.name[lang]);

        self.category_badge(draw, (area.x + self.dp(18.0), area.y + self.dp(18.0)), &TYPES[p.first_type()], false);
        let close = self.dp(46.0);
        let title = Rect::new(area.x + self.dp(46.0), area.y, area.w - self.dp(46.0) - close, 0.0);
        self.heading(draw, area, "");
        let mut y = area.y + self.paragraph(draw, title, area.y, 19.0, TEXT, if p.name.is_empty() { s.unnamed } else { p.name });
        y += self.paragraph(draw, title, y, 13.0, ACCENT, &types.collect::<Vec<_>>().join(" · "));
        y = y.max(area.y + self.dp(42.0));

        let position = if p.has_position() { format!("X {:.0} · Y {:.0}", p.x, p.y) } else { s.no_position.to_string() };
        let place_line = if p.region.is_empty() { position } else { format!("{} · {position}", p.region) };
        y += self.paragraph(draw, area, y, 13.5, MUTED, &place_line) + self.dp(4.0);

        if p.is_safe() {
            let [location, clue, code, mission] = p.fields;
            y += self.fact(draw, area, y, s.mission, mission);
            y += self.fact(draw, area, y, &p.tags.replace(' ', " · "), location);
            if self.revealed {
                y += self.paragraph(draw, area, y, 11.5, MUTED, s.code) - self.dp(4.0);
                y += self.paragraph(draw, area, y, 26.0, GOLD, code);
                y += self.fact(draw, area, y, s.clue, clue);
            }
        } else {
            if p.name.is_empty() {
                y += self.paragraph(draw, area, y, 14.0, TEXT, s.not_identified);
            }
            y += self.fact(draw, area, y, s.real_world, p.fields[0]);
            y += self.fact(draw, area, y, s.tags, &p.tags.replace(' ', " · "));
        }

        let favorite = if self.is_favorite[index] { (icons::STAR, GOLD & 0xb0b0b0ff) } else { (icons::STAR_OUTLINE, RAISED) };
        let mut row = vec![(favorite.0, s.favorite, favorite.1, Action::Favorite)];
        if p.is_safe() && !self.revealed {
            row.push((icons::EYE, s.reveal, ACCENT, Action::Reveal));
        }
        y += self.dp(4.0);
        y + self.buttons(draw, area, y, &row) - self.dp(8.0) - area.y
    }

    fn marker_body(&mut self, draw: &mut Draw, area: Rect) -> f32 {
        let s = self.strings();
        let Selection::Marker(index) = self.selection else { return 0.0 };
        let m = self.data.markers[index].clone();
        let kind = &KINDS[m.kind];
        self.category_badge(draw, (area.x + self.dp(18.0), area.y + self.dp(18.0)), kind, true);
        let column = Rect::new(area.x + self.dp(46.0), area.y, area.w - self.dp(92.0), 0.0);
        self.heading(draw, area, "");
        let mut y = area.y + self.paragraph(draw, column, area.y, 19.0, TEXT, kind.name[self.lang()]);
        y += self.paragraph(draw, column, y, 13.5, MUTED, &format!("X {:.0} · Y {:.0}", m.x, m.y)) + self.dp(4.0);
        y += self.fact(draw, area, y, s.note, &m.note);
        let found = if m.found { GREEN & 0x90b0a0ff } else { RAISED };
        y += self.buttons(draw, area, y, &[(icons::CHECK, s.found, found, Action::Found), (icons::PENCIL, s.note, RAISED, Action::Open(Sheet::Note))]);
        y += self.buttons(draw, area, y, &[(kind.icon, s.kind, RAISED, Action::ChangeKind), (icons::DELETE, s.delete, RAISED, Action::Delete)]);
        y - self.dp(8.0) - area.y
    }
}
