//! Shared drawing helpers: panels with a rounded "pill" header, header buttons.

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::theme;

pub const HEADER_H: f32 = 34.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HeaderButton {
    Minus,
    Plus,
    Up,
    Down,
}

pub struct PanelResponse {
    /// Click on the header title.
    pub title: Response,
    pub button: Option<HeaderButton>,
    /// Area below the header for content.
    pub body: Rect,
}

/// Draw a panel: pill-shaped header with `title` and optional buttons, and
/// return the body rectangle for the caller to fill.
pub fn panel(ui: &mut Ui, rect: Rect, id: &str, title: &str, buttons: &[HeaderButton]) -> PanelResponse {
    let painter = ui.painter_at(rect.expand(2.0));
    let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), HEADER_H));
    painter.rect_filled(header, CornerRadius::same(16), theme::pal().header_fill);
    painter.rect_stroke(
        header,
        CornerRadius::same(16),
        Stroke::new(2.5, theme::pal().header_border),
        StrokeKind::Inside,
    );

    // Buttons on the right.
    let mut clicked = None;
    let bw = 62.0f32.min(header.width() / 9.0);
    let mut x = header.right() - 8.0;
    for b in buttons.iter().rev() {
        let r = Rect::from_min_max(Pos2::new(x - bw, header.top() + 5.0), Pos2::new(x, header.bottom() - 5.0));
        x -= bw + 4.0;
        let resp = ui.interact(r, ui.id().with((id, *b as u8)), Sense::click());
        draw_button(ui, r, *b, resp.hovered());
        if resp.clicked() {
            clicked = Some(*b);
        }
    }

    let title_rect = Rect::from_min_max(header.min + Vec2::new(14.0, 0.0), Pos2::new(x, header.bottom()));
    let title_resp = ui.interact(title_rect, ui.id().with((id, "title")), Sense::click());
    // Shrink the title to fit the space left of the buttons.
    let mut size = HEADER_H * 0.82;
    let width = ui.painter().layout_no_wrap(title.to_string(), theme::serif(size), theme::pal().text).size().x;
    if width > title_rect.width() - 6.0 {
        size *= (title_rect.width() - 6.0) / width;
    }
    let font = theme::serif(size);
    let painter = ui.painter_at(title_rect);
    painter.text(title_rect.left_center(), Align2::LEFT_CENTER, title, font, theme::pal().text);

    let body = Rect::from_min_max(Pos2::new(rect.left(), header.bottom() + 6.0), rect.max);
    PanelResponse { title: title_resp.on_hover_cursor(egui::CursorIcon::PointingHand), button: clicked, body }
}

fn draw_button(ui: &Ui, r: Rect, b: HeaderButton, hovered: bool) {
    let p = ui.painter();
    let radius = CornerRadius::same((r.height() / 2.0) as u8);
    let (top, bottom) = if hovered {
        (theme::pal().button_top.gamma_multiply(1.1), theme::pal().button_bottom.gamma_multiply(1.15))
    } else {
        (theme::pal().button_top, theme::pal().button_bottom)
    };
    p.rect_filled(r, radius, bottom);
    let upper = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.center().y));
    p.rect_filled(upper.shrink2(Vec2::new(4.0, 1.0)), radius, top);
    p.rect_stroke(r, radius, Stroke::new(1.0, theme::pal().button_border), StrokeKind::Inside);
    let c = r.center();
    let s = r.height() * 0.28;
    let white = Stroke::new(3.0, Color32::WHITE);
    match b {
        HeaderButton::Minus => {
            p.line_segment([c - Vec2::new(s, 0.0), c + Vec2::new(s, 0.0)], white);
        }
        HeaderButton::Plus => {
            p.line_segment([c - Vec2::new(s, 0.0), c + Vec2::new(s, 0.0)], white);
            p.line_segment([c - Vec2::new(0.0, s), c + Vec2::new(0.0, s)], white);
        }
        HeaderButton::Up | HeaderButton::Down => {
            let d = if b == HeaderButton::Up { -1.0 } else { 1.0 };
            let tip = c + Vec2::new(0.0, d * s * 1.1);
            let base_y = c.y - d * s * 0.1;
            let pts = vec![tip, Pos2::new(c.x - s * 1.2, base_y), Pos2::new(c.x + s * 1.2, base_y)];
            p.add(egui::Shape::convex_polygon(pts, Color32::WHITE, Stroke::NONE));
            let stem = Rect::from_center_size(Pos2::new(c.x, base_y - d * s * 0.45), Vec2::new(s * 0.9, s * 0.9));
            p.rect_filled(stem, 0.0, Color32::WHITE);
        }
    }
}

/// Peach content box with a dark border, as used for charts, tables and lists.
pub fn content_box(ui: &Ui, rect: Rect) {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, theme::pal().panel_bg);
    p.rect_stroke(rect, 0.0, Stroke::new(1.5, theme::pal().panel_border), StrokeKind::Inside);
}

/// A standalone round −/+/↑/↓ button in the same style as the panel headers.
pub fn step_button(ui: &mut Ui, b: HeaderButton) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 24.0), Sense::click());
    draw_button(ui, rect, b, resp.hovered());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Screens narrower than this (in points) get single-column forms and
/// windows kept within the screen width (phones in portrait).
const NARROW_W: f32 = 600.0;

/// `ui.horizontal` for a row with combo boxes: as tall as a button from the
/// start. A combo box takes the row's height as it finds it, so in a row
/// that grew (the font's text is taller than egui's default row) each one after
/// the first came out taller and lower.
pub fn row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let button_h = ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y;
    ui.scope(|ui| {
        let s = ui.spacing_mut();
        s.interact_size.y = s.interact_size.y.max(button_h);
        ui.horizontal(add).inner
    })
}

/// `ui.horizontal_wrapped`, its rows as tall as a button from the start.
/// egui centres each widget on its row and grows the row downward as taller
/// widgets arrive, so with the font's tall line box each combo box or button
/// sat a little lower than the one before.
pub fn wrapped_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.horizontal_wrapped(|ui| {
        let button_h = ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y;
        let s = ui.spacing_mut();
        s.interact_size.y = s.interact_size.y.max(button_h);
        ui.set_row_height(ui.spacing().interact_size.y);
        add(ui)
    })
}

/// In a [`wrapped_row`], start a new line if a combo box showing `text`
/// (at least `min_width` wide, as given to `ComboBox::width`, or egui's
/// default) would not fit on this one, with `before` more points for what
/// should stay on its line (a label). egui puts each combo box in its own
/// `ui.horizontal`, which `horizontal_wrapped` never moves to the next line.
pub fn wrap_for_combo(ui: &mut Ui, text: &str, min_width: Option<f32>, before: f32) {
    let s = ui.spacing();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_w = ui.painter().layout_no_wrap(text.to_string(), font, egui::Color32::WHITE).size().x;
    let inner =
        (text_w + s.icon_spacing + s.icon_width).max(min_width.unwrap_or(s.combo_width) - 2.0 * s.button_padding.x);
    let w = inner + 2.0 * s.button_padding.x + before;
    let at_line_start = ui.cursor().min.x <= ui.max_rect().min.x + 0.5;
    if !at_line_start && ui.available_size_before_wrap().x < w {
        ui.end_row();
    }
}

pub fn narrow(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < NARROW_W
}

/// The id of the [`window`] with this English title, in every language.
pub fn window_id(title: &str) -> egui::Id {
    egui::Id::new(("centred_window", title))
}

/// A tool window that first appears centred on the screen and stays within
/// it, never wider than the screen (a portrait tablet included). `title` is
/// its English title, shown translated; it also gives the [`window_id`].
pub fn window<'a>(ctx: &egui::Context, title: &'static str) -> egui::Window<'a> {
    let screen = ctx.content_rect();
    let w = egui::Window::new(crate::i18n::tr(title))
        .id(window_id(title))
        .pivot(Align2::CENTER_CENTER)
        .default_pos(screen.center())
        .max_width(screen.width() - 16.0)
        .constrain_to(screen);
    // On a narrow screen, scrolling within the screen's height. (On larger
    // screens windows fit their contents: egui's scrolling window keeps its
    // starting height whatever its contents, so tall windows scroll their own
    // lists, or set a height as Birth Panchanga does.)
    if narrow(ctx) {
        w.max_height(screen.height() * 0.85).vscroll(true)
    } else {
        w
    }
}

/// Rows of label + control: a two-column grid, or on a narrow screen each
/// label above its control.
pub fn form(ui: &mut Ui, id: &str, narrow: bool, label_w: f32, rows: impl FnOnce(&mut Ui)) {
    if narrow {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            rows(ui)
        });
    } else {
        egui::Grid::new(id).num_columns(2).spacing([12.0, 8.0]).min_col_width(label_w).show(ui, rows);
    }
}

/// One row of a [`form`]; returns the label (for a tooltip).
pub fn form_row(ui: &mut Ui, narrow: bool, label: &str, control: impl FnOnce(&mut Ui)) -> Response {
    if narrow {
        let r = ui.label(egui::RichText::new(label).weak());
        control(ui);
        ui.add_space(6.0);
        r
    } else {
        let r = ui.label(label);
        control(ui);
        ui.end_row();
        r
    }
}

/// The text fields of a form, in the order Tab and Enter walk them.
///
/// The keys are handled before the fields are drawn, moving the focus from one
/// field straight to the next. Were Enter left to the field, no field would
/// have the focus for a frame, which on Android closes the keyboard. The field
/// losing the focus still commits its value.
pub struct FieldOrder {
    key: egui::Id,
    ids: Vec<egui::Id>,
    moved_to: Option<egui::Id>,
}

impl FieldOrder {
    /// Call before drawing the fields. Uses the order recorded last frame.
    pub fn begin(ctx: &egui::Context, name: &str) -> Self {
        let key = egui::Id::new(("field_order", name));
        let last: Vec<egui::Id> = ctx.data_mut(|d| d.get_temp(key)).unwrap_or_default();
        let focused = ctx.memory(|m| m.focused());
        let at = focused.and_then(|f| last.iter().position(|id| *id == f));
        let mut moved_to = None;
        // Focus in some other window keeps the keys for itself.
        if !last.is_empty() && (at.is_some() || focused.is_none()) {
            let target = ctx.input_mut(|i| {
                // Shift first: the plain shortcut also matches with Shift held.
                if i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab) {
                    Some(tab_target(last.len(), at, true))
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Tab) {
                    Some(tab_target(last.len(), at, false))
                } else if enter_target(last.len(), at).is_some()
                    && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                {
                    enter_target(last.len(), at)
                } else {
                    None
                }
            });
            if let Some(t) = target {
                moved_to = Some(last[t]);
                ctx.memory_mut(|m| {
                    // egui has already read Tab; this cancels its own move.
                    m.move_focus(egui::FocusDirection::None);
                    m.request_focus(last[t]);
                });
            }
        }
        Self { key, ids: Vec::with_capacity(last.len()), moved_to }
    }

    /// Add the next field.
    pub fn add(&mut self, field: Response) -> Response {
        self.ids.push(field.id);
        if self.moved_to == Some(field.id) {
            // In a scrolling window the field may be off screen.
            field.scroll_to_me(None);
        }
        field
    }

    /// Call after the last field.
    pub fn finish(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(self.key, self.ids));
    }
}

/// Tab wraps around; from no field it enters at either end.
fn tab_target(len: usize, at: Option<usize>, back: bool) -> usize {
    match (at, back) {
        (Some(i), false) => (i + 1) % len,
        (Some(i), true) => (i + len - 1) % len,
        (None, false) => 0,
        (None, true) => len - 1,
    }
}

/// Enter goes to the next field; on the last one it is left to the field,
/// which ends the editing (and closes Android's keyboard).
fn enter_target(len: usize, at: Option<usize>) -> Option<usize> {
    at.map(|i| i + 1).filter(|n| *n < len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    /// One frame of a form with a text field and two numbers; returns their ids.
    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        name: &mut String,
        day: &mut u32,
        month: &mut u32,
    ) -> Vec<egui::Id> {
        let input = egui::RawInput { events, ..Default::default() };
        let mut ids = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let mut fields = FieldOrder::begin(&ctx, "test");
            ids.push(fields.add(ui.add(egui::TextEdit::singleline(name))).id);
            ids.push(fields.add(ui.add(egui::DragValue::new(day).range(1..=31))).id);
            let _ = ui.button("Skipped");
            ids.push(fields.add(ui.add(egui::DragValue::new(month).range(1..=12))).id);
            fields.finish(&ctx);
        });
        output.textures_delta.clear();
        ids
    }

    /// View ▸ Hints off is a tooltip delay no one waits out: a resting cursor
    /// gets the hint with egui's delay, never with that one.
    #[test]
    fn hints_off_by_delay() {
        for (delay, shown) in [(0.5, true), (1e9, false)] {
            let ctx = egui::Context::default();
            ctx.global_style_mut(|s| s.interaction.tooltip_delay = delay);
            let mut open = false;
            for i in 0..40 {
                let mut input = egui::RawInput { time: Some(i as f64 * 0.1), ..Default::default() };
                if i == 1 {
                    input.events.push(egui::Event::PointerMoved(egui::pos2(20.0, 15.0)));
                }
                let mut output = ctx.run_ui(input, |ui| {
                    let r = ui.button("A button with a hint").on_hover_text("The hint");
                    open = r.is_tooltip_open();
                });
                output.textures_delta.clear();
            }
            assert_eq!(open, shown, "delay {delay}");
        }
    }

    #[test]
    fn tab_and_enter_walk_the_fields() {
        let ctx = egui::Context::default();
        let (mut name, mut day, mut month) = (String::new(), 1, 1);
        let none = egui::Modifiers::NONE;
        let shift = egui::Modifiers::SHIFT;
        let focused = |ctx: &egui::Context| ctx.memory(|m| m.focused());
        let ids = frame(&ctx, vec![], &mut name, &mut day, &mut month);
        frame(&ctx, vec![], &mut name, &mut day, &mut month);
        assert_eq!(focused(&ctx), None);

        // Tab from nowhere enters at the first field, then skips the button.
        frame(&ctx, vec![key(egui::Key::Tab, none)], &mut name, &mut day, &mut month);
        assert_eq!(focused(&ctx), Some(ids[0]));
        frame(&ctx, vec![key(egui::Key::Tab, none)], &mut name, &mut day, &mut month);
        assert_eq!(focused(&ctx), Some(ids[1]));
        frame(&ctx, vec![key(egui::Key::Tab, none)], &mut name, &mut day, &mut month);
        assert_eq!(focused(&ctx), Some(ids[2]));
        frame(&ctx, vec![key(egui::Key::Tab, none)], &mut name, &mut day, &mut month);
        assert_eq!(focused(&ctx), Some(ids[0]));
        frame(&ctx, vec![key(egui::Key::Tab, shift)], &mut name, &mut day, &mut month);
        assert_eq!(focused(&ctx), Some(ids[2]));
        frame(&ctx, vec![key(egui::Key::Tab, shift)], &mut name, &mut day, &mut month);
        assert_eq!(focused(&ctx), Some(ids[1]));

        // Typing a number and pressing Enter keeps it and moves on.
        let typed = vec![egui::Event::Text("15".into())];
        frame(&ctx, typed, &mut name, &mut day, &mut month);
        frame(&ctx, vec![key(egui::Key::Enter, none)], &mut name, &mut day, &mut month);
        assert_eq!(day, 15);
        assert_eq!(focused(&ctx), Some(ids[2]));

        // Enter on the last field ends the editing.
        frame(&ctx, vec![key(egui::Key::Enter, none)], &mut name, &mut day, &mut month);
        assert_eq!(focused(&ctx), None);
    }
}
