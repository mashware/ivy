use crate::theme::Theme;
use eframe::egui::{self, Color32, FontId, Stroke, TextStyle};

pub(super) const GREEN: Color32 = rgb(0x4ac26b);
pub(super) const CLAUDE: Color32 = rgb(0xd97757);
pub(super) const CODEX: Color32 = rgb(0x4ea1ff);

pub(super) const fn rgb(value: u32) -> Color32 {
    Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub base: Color32,
    pub card: Color32,
    pub line: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
}

impl Palette {
    pub(super) fn of(ctx: &egui::Context, theme: &Theme) -> Self {
        let roles = crate::ui::style::roles(ctx, theme);
        if *theme == Theme::default() {
            // D138: the approved default artboard; custom themes retain D98's roles.
            Self {
                base: rgb(0x0d1013),
                card: rgb(0x16191c),
                line: rgb(0x2a2f34),
                ink: rgb(0xe6e8ea),
                muted: rgb(0x9aa3ab),
                green: GREEN,
                amber: rgb(0xe5a03b),
                red: roles.block,
            }
        } else {
            Self {
                base: roles.base,
                card: roles.raised,
                line: roles.line2,
                ink: roles.tx,
                muted: roles.tx3,
                green: roles.accent,
                amber: roles.wait,
                red: roles.block,
            }
        }
    }

    pub(super) fn dialog(self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.base)
            .stroke(Stroke::new(1.0, self.line))
            .corner_radius(10)
            .inner_margin(0)
    }
}

pub(super) fn apply(ui: &mut egui::Ui, theme: &Theme) {
    crate::ui::floating::style(ui, theme);
    let p = Palette::of(ui.ctx(), theme);
    let s = ui.style_mut();
    for (role, size) in [
        (TextStyle::Body, 13.0),
        (TextStyle::Button, 13.0),
        (TextStyle::Small, 12.0),
        (TextStyle::Heading, 15.0),
        (TextStyle::Monospace, 13.0),
    ] {
        s.text_styles.insert(
            role.clone(),
            if role == TextStyle::Monospace {
                FontId::monospace(size)
            } else {
                FontId::proportional(size)
            },
        );
    }
    s.spacing.item_spacing = egui::vec2(8.0, 6.0);
    s.spacing.button_padding = egui::vec2(10.0, 6.0);
    s.spacing.interact_size.y = 28.0;
    s.spacing.combo_width = 110.0;
    let v = &mut s.visuals;
    v.override_text_color = Some(p.ink);
    v.weak_text_color = Some(p.muted);
    v.window_fill = p.base;
    v.panel_fill = p.card;
    v.extreme_bg_color = p.base;
    v.faint_bg_color = p.card;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.hyperlink_color = p.green;
    v.warn_fg_color = p.amber;
    v.error_fg_color = p.red;
    v.selection.bg_fill = p.line;
    v.selection.stroke = Stroke::new(1.0, p.ink);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    for widget in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(6);
        widget.fg_stroke = Stroke::new(1.0, p.ink);
        widget.bg_stroke = Stroke::new(1.0, p.line);
    }
    v.widgets.inactive.bg_fill = p.card;
    v.widgets.inactive.weak_bg_fill = p.card;
    v.widgets.hovered.bg_fill = p.line;
    v.widgets.hovered.weak_bg_fill = p.line;
}

pub(super) fn palette(ui: &egui::Ui) -> Palette {
    let v = ui.visuals();
    Palette {
        base: v.window_fill,
        card: v.panel_fill,
        line: v.window_stroke.color,
        ink: v.text_color(),
        muted: v.weak_text_color(),
        green: v.hyperlink_color,
        amber: v.warn_fg_color,
        red: v.error_fg_color,
    }
}

/// Row separators sit halfway between the card fill and its border, as the artboard draws them.
pub(super) fn rule(ui: &egui::Ui) -> Color32 {
    let p = palette(ui);
    p.card.lerp_to_gamma(p.line, 0.5)
}

pub(super) fn readable_ink(ui: &egui::Ui, candidate: Color32) -> Color32 {
    let p = palette(ui);
    if crate::theme::project_ink_contrast(candidate, p.card) >= 4.5 {
        candidate
    } else {
        p.muted
    }
}

pub(super) fn card(ui: &egui::Ui) -> egui::Frame {
    let p = palette(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(8)
        .inner_margin(16)
}

/// The artboards' 600-weight titles: egui's `strong()` only brightens the regular face.
pub(super) fn heading(ui: &mut egui::Ui, text: &str, size: f32) -> egui::Response {
    let font = FontId::new(size, crate::fonts::ui_weight(ui.ctx(), 600));
    ui.add(egui::Label::new(egui::RichText::new(text).font(font).color(palette(ui).ink)).truncate())
}

/// A card title with its muted meta on the right, as every artboard card opens.
pub(super) fn card_header(
    ui: &mut egui::Ui,
    title: &str,
    meta: Option<&str>,
    link: bool,
) -> Option<egui::Response> {
    let mut meta_response = None;
    ui.scope(|ui| {
        // A text row, not a control row: egui's 28-point interact height is not the artboard's.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            let meta_width = meta.map_or(0.0, |m| {
                ui.painter()
                    .layout_no_wrap(m.to_owned(), FontId::proportional(12.0), palette(ui).muted)
                    .size()
                    .x
            });
            let title_width = (ui.available_width() - meta_width - 12.0).max(40.0);
            ui.allocate_ui_with_layout(
                egui::vec2(title_width, 0.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| heading(ui, title, 15.0),
            );
            if let Some(meta) = meta {
                // Left to right with explicit space: an egui label in a right-to-left layout
                // paints its text past its own hit box, so a link there cannot be clicked.
                ui.add_space((ui.available_width() - meta_width).max(0.0));
                meta_response = Some(if link {
                    self::link(ui, meta)
                } else {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(meta)
                                .size(12.0)
                                .color(palette(ui).muted),
                        )
                        .truncate(),
                    )
                });
            }
        });
    });
    meta_response
}

pub(super) fn link(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let p = palette(ui);
    let label = ui.add(
        egui::Label::new(egui::RichText::new(text).size(12.0).color(p.muted))
            .sense(egui::Sense::click()),
    );
    // The card header lays text rows at their glyph height; give the click a usable margin.
    let response = label.clone()
        | ui.interact(
            label.rect.expand2(egui::vec2(4.0, 4.0)),
            label.id.with("target"),
            egui::Sense::click(),
        );
    if response.hovered() {
        ui.painter().hline(
            label.rect.x_range(),
            label.rect.bottom(),
            Stroke::new(1.0, p.muted),
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn note(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text.into())
                .size(12.0)
                .color(palette(ui).muted),
        )
        .wrap(),
    )
}

pub(super) fn segment(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    let p = palette(ui);
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(if selected { p.ink } else { p.muted }))
            .fill(if selected {
                p.line
            } else {
                Color32::TRANSPARENT
            })
            .stroke(Stroke::NONE)
            .corner_radius(6),
    )
}

pub(super) fn dot(ui: &mut egui::Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

pub(super) fn text_width(ui: &egui::Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE)
        .size()
        .x
        .ceil()
}

/// Paints `text` inside `rect` and nowhere else; callers attach the full text with `hover`.
pub(super) fn paint_text(
    ui: &egui::Ui,
    rect: egui::Rect,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
    right: bool,
) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let x = if right {
        rect.right() - galley.size().x
    } else {
        rect.left()
    };
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(
            egui::pos2(x, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
}

/// A single-line galley cut with `…` to `width`, so a long model name never runs under the
/// next column.
pub(super) fn truncated(
    ui: &egui::Ui,
    text: &str,
    size: f32,
    color: egui::Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        egui::FontId::proportional(size),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

pub(super) fn hover(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    text: String,
) {
    ui.interact(rect, ui.id().with(id), egui::Sense::hover())
        .on_hover_text(text);
}

pub(super) fn card_bottom(ui: &egui::Ui) -> f32 {
    let start = ui.cursor().top();
    let clip = ui.clip_rect();
    start + (clip.bottom() - start - 16.0).clamp(0.0, (clip.height() - 16.0).max(0.0))
}

pub(super) fn cell_rect(row: egui::Rect, (x, width): (f32, f32)) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(row.left() + x, row.top()),
        egui::vec2(width, row.height()),
    )
}

/// A history card: header with meta, a table that scrolls sideways under its floors, a footer.
pub(super) fn table_card(
    ui: &mut egui::Ui,
    title: &str,
    meta: &str,
    meta_hover: String,
    body: impl FnOnce(&mut egui::Ui),
    after: impl FnOnce(&mut egui::Ui, f32),
) {
    let bottom = card_bottom(ui);
    card(ui).inner_margin(0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 16,
                right: 16,
                top: 16,
                bottom: 12,
            })
            .show(ui, |ui| {
                if let Some(meta) = card_header(ui, title, Some(meta), false) {
                    meta.on_hover_text(meta_hover);
                }
            });
        body(ui);
        after(ui, bottom);
    });
}
