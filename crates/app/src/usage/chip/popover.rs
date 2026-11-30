//! The summary that opens under the chip: with two agents on the chip, a tab each with a small bar
//! of the window the chip shows first for it; a header with when it was read; each window with
//! its use, reset and pace; and a way into AI usage. It floats like a menu but is not modal, by decision (#283): it takes no keys, claims
//! the pointer over its own rectangle only and does not dim the consoles, since only modal
//! surfaces may. `summary_tests.rs` holds it to that.

use super::summary::{Body, Panel, Row, describe};
use super::surface::{dot, ink};
use super::{Agent, Source, Tone, headline, shown};
use crate::{Window, theme::Roles};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Rect, Sense, Stroke, pos2, vec2};

const WIDTH: f32 = 380.0;
/// The tab row's padding; the gap between its two tabs is `GAP`.
const TABS_PAD: f32 = 10.0;
const TAB_HEIGHT: f32 = 44.0;
/// The sections' side and vertical padding.
const SIDE: f32 = 16.0;
const SECTION: f32 = 12.0;
const LINE: f32 = 16.0;
/// A window's block: name, bar, figures and, where known, pace.
const BAR: f32 = 6.0;
const GAP: f32 = 6.0;
const BETWEEN: f32 = 14.0;
const FOOTER_ROW: f32 = 36.0;
const FOOTER_PAD: f32 = 6.0;
const FOOTER_NOTE: f32 = 18.0;

fn proportional(size: f32) -> FontId {
    FontId::proportional(size)
}

/// The header's height: name, then each of «Updated …», the stale note and the failure that are
/// there.
fn header_height(panel: &Panel) -> f32 {
    let notes = [
        panel.updated.is_some(),
        panel.stale.is_some(),
        panel.failure.is_some(),
    ]
    .into_iter()
    .filter(|present| *present)
    .count();
    4.0 + 20.0 + notes as f32 * (2.0 + LINE) + SECTION
}

fn row_height(row: &Row) -> f32 {
    LINE + GAP + BAR + GAP + LINE + if row.pace.is_some() { 4.0 + LINE } else { 0.0 }
}

fn body_height(panel: &Panel) -> f32 {
    let inner = match &panel.body {
        Body::Message { hint, .. } => LINE + if hint.is_some() { 4.0 + LINE } else { 0.0 },
        Body::Windows(rows) => {
            rows.iter().map(row_height).sum::<f32>() + BETWEEN * rows.len().saturating_sub(1) as f32
        }
    };
    2.0 * SECTION + inner
}

/// Paints the summary under `chip` while it is open; returns whether «Open AI usage» was chosen.
/// Without a chip this frame — a compact bar, or nothing enabled — it closes.
pub(crate) fn show(window: &mut Window, ctx: &egui::Context, chip: Option<Rect>) -> bool {
    let state = &mut window.usage.chip;
    state.summary = None;
    let (Some(chip), true, Some(claude), Some(codex)) = (
        chip.or(state.anchor),
        state.popover,
        state.claude.clone(),
        state.codex.clone(),
    ) else {
        // The tab picked is remembered only while the summary stays open: it opens again on the
        // chip's first agent.
        state.popover = false;
        state.tab = None;
        return false;
    };
    // Only the agents the chip renders get a tab, and it opens on the first of them.
    let agents = shown(&claude, &codex);
    let cost_only = agents.is_empty();
    if cost_only && !state.cost.enabled {
        state.popover = false;
        return false;
    }
    let first = agents.first().copied().unwrap_or(Agent::Claude);
    let tab = state
        .tab
        .filter(|tab| agents.contains(tab))
        .unwrap_or(first);
    let tabbed = agents.len() > 1;
    // Claude has no reads to turn on; when it is not on the chip the footer says where it comes
    // from instead of a tab with nothing in it.
    let claude_hint = !cost_only && matches!(claude, Source::Off);
    let cost = state.cost.clone();
    let reset_scroll = !state.was_open;
    let percent_mode = state.preferences.percent;
    let now = window.usage.epoch();
    let source = match tab {
        Agent::Claude => &claude,
        Agent::Codex => &codex,
    };
    let mut panel = if cost_only {
        super::cost::without_allowances(&claude, &codex)
    } else {
        describe(tab, source, now, &chrono::Local)
    };
    super::preferences::summary(&mut panel, percent_mode);
    let tabs_height = if tabbed {
        2.0 * TABS_PAD + TAB_HEIGHT
    } else {
        TABS_PAD
    };
    let footer_height = 2.0 * FOOTER_PAD + FOOTER_ROW + if claude_hint { FOOTER_NOTE } else { 0.0 };
    let height = tabs_height
        + header_height(&panel)
        + 1.0
        + body_height(&panel)
        + 1.0
        + if cost.enabled {
            super::cost::HEIGHT + 1.0
        } else {
            0.0
        }
        + footer_height;
    let screen = ctx.content_rect();
    let left = (chip.right() - WIDTH).clamp(screen.left(), (screen.right() - WIDTH).max(0.0));
    let top = (chip.bottom() + 6.0)
        .min((screen.bottom() - footer_height - 6.0).max(screen.top()))
        .max(screen.top());
    let available = (screen.bottom() - top - 6.0).max(0.0);
    let rect = Rect::from_min_size(
        pos2(left, top),
        vec2(WIDTH.min(screen.width()), height.min(available)),
    );
    let roles = crate::ui::style::roles(ctx, &window.theme);
    let id = egui::Id::new("usage-chip-summary");
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .movable(false)
        .constrain(false)
        .show(ctx, |registered| {
            registered.allocate_rect(rect, Sense::hover());
        });
    let mut ui = egui::Ui::new(
        ctx.clone(),
        id.with("content"),
        egui::UiBuilder::new().layer_id(layer).max_rect(rect),
    );
    let radius = crate::theme::metrics::RADIUS_FLOATING;
    ctx.layer_painter(layer)
        .add(roles.shadow.as_shape(rect, radius));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, radius, roles.raised);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, roles.line2),
        egui::StrokeKind::Inside,
    );
    let paint = Paint {
        painter: &painter,
        roles: &roles,
        rect,
    };
    let mut chosen = None;
    let content_height = height - footer_height;
    let viewport = Rect::from_min_max(
        rect.min,
        pos2(
            rect.right(),
            (rect.bottom() - footer_height).max(rect.top()),
        ),
    );
    let mut content_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("scroll-viewport")
            .max_rect(viewport),
    );
    let mut scrolling = egui::ScrollArea::vertical()
        .id_salt((id, tab.name()))
        .max_height(viewport.height())
        .content_margin(egui::Margin::ZERO)
        .auto_shrink([false, false])
        .scroll_source(egui::scroll_area::ScrollSource {
            scroll_bar: true,
            drag: egui::scroll_area::DragScroll::Never,
            mouse_wheel: true,
        });
    if reset_scroll {
        scrolling = scrolling.vertical_scroll_offset(0.0);
    }
    scrolling.show(&mut content_ui, |scrolled| {
        scrolled.set_min_height(content_height);
        let rect = Rect::from_min_size(
            scrolled.min_rect().min,
            vec2(scrolled.available_width(), content_height),
        );
        let painter = scrolled.painter_at(rect);
        let paint = Paint {
            painter: &painter,
            roles: &roles,
            rect,
        };
        let tab_width = (rect.width() - 2.0 * TABS_PAD - GAP) / 2.0;
        let sources = [(Agent::Claude, &claude), (Agent::Codex, &codex)];
        let tabs = sources
            .into_iter()
            .filter(|(agent, _)| tabbed && agents.contains(agent));
        for (index, (agent, source)) in tabs.enumerate() {
            let target = Rect::from_min_size(
                pos2(
                    rect.left() + TABS_PAD + index as f32 * (tab_width + GAP),
                    rect.top() + TABS_PAD,
                ),
                vec2(tab_width, TAB_HEIGHT),
            );
            let response = scrolled.interact(target, id.with(agent.name()), Sense::CLICK);
            let mini = headline(agent, source, now);
            paint.tab(
                target,
                agent,
                agent == tab,
                response.hovered(),
                mini,
                window,
            );
            if response.clicked() {
                chosen = Some(agent);
            }
        }
        let mut y = rect.top() + tabs_height;
        y = paint.header(y, if cost_only { "AI usage" } else { tab.name() }, &panel);
        paint.rule(y);
        y = paint.body(y + 1.0, tab, &panel, window);
        paint.rule(y);
        if cost.enabled {
            let platform = (!cost_only)
                .then(|| super::cost::platform_note(&claude, &codex))
                .flatten();
            super::cost::paint(&painter, &roles, rect, y + 1.0, &cost, platform);
            y += super::cost::HEIGHT + 1.0;
            paint.rule(y);
        }
    });
    let footer_top = (rect.bottom() - footer_height).max(rect.top());
    paint.rule(footer_top);
    let row = Rect::from_min_size(
        pos2(rect.left() + FOOTER_PAD, footer_top + FOOTER_PAD),
        vec2(rect.width() - 2.0 * FOOTER_PAD, FOOTER_ROW),
    );
    let open_row = Rect::from_min_max(row.min, pos2(row.center().x, row.bottom()));
    let customize = Rect::from_min_max(pos2(row.center().x, row.top()), row.max);
    let response = ui.interact(open_row, id.with("open"), Sense::CLICK);
    paint.footer(open_row, response.hovered());
    let customize_response = ui.interact(customize, id.with("customize"), Sense::CLICK);
    if customize_response.hovered() {
        painter.rect_filled(customize, 6, roles.hover);
    }
    paint.text(
        customize.center(),
        Align2::CENTER_CENTER,
        "Customize the bar…",
        proportional(12.0),
        roles.tx2,
    );
    let customize_chosen = customize_response.clicked();
    if claude_hint {
        paint.text(
            pos2(rect.left() + SIDE, row.bottom() + FOOTER_NOTE / 2.0),
            Align2::LEFT_CENTER,
            "Claude: start it with reporting from AI usage",
            proportional(11.0),
            roles.tx3,
        );
    }
    let open_usage = response.clicked();
    let state = &mut window.usage.chip;
    if let Some(agent) = chosen {
        state.tab = Some(agent);
        ctx.request_repaint();
    }
    if open_usage || customize_chosen {
        state.popover = false;
    } else {
        state.summary = Some(rect);
    }
    if customize_chosen {
        window.settings_editor.open_usage_from_chrome();
        ctx.request_repaint();
    }
    open_usage
}

struct Paint<'a> {
    painter: &'a Painter,
    roles: &'a Roles,
    rect: Rect,
}

impl Paint<'_> {
    fn text(&self, at: egui::Pos2, align: Align2, text: &str, font: FontId, color: Color32) {
        self.painter.text(at, align, text, font, color);
    }

    fn rule(&self, y: f32) {
        self.painter.line_segment(
            [
                pos2(self.rect.left(), y + 0.5),
                pos2(self.rect.right(), y + 0.5),
            ],
            Stroke::new(1.0, self.roles.line),
        );
    }

    /// A bar filling `span`, coloured to `used` percent of its width in `fill`.
    fn bar(&self, span: Rect, used: Option<f64>, fill: Color32) {
        let radius = span.height() / 2.0;
        self.painter.rect_filled(span, radius, self.roles.line);
        if let Some(used) = used {
            let share = (used.clamp(0.0, 100.0) / 100.0) as f32;
            let filled = Rect::from_min_size(span.min, vec2(span.width() * share, span.height()));
            self.painter.rect_filled(filled, radius, fill);
        }
    }

    fn fill(&self, tone: Tone, agent: Agent, window: &Window) -> Color32 {
        ink(tone, self.roles, dot(agent, &window.theme))
    }

    fn tab(
        &self,
        target: Rect,
        agent: Agent,
        on: bool,
        hovered: bool,
        mini: Option<(f64, Tone)>,
        window: &Window,
    ) {
        if on || hovered {
            self.painter.rect_filled(
                target,
                crate::theme::metrics::RADIUS_CONTROL,
                self.roles.hover,
            );
        }
        let label = agent.name();
        let font = proportional(13.0);
        let width = self
            .painter
            .layout_no_wrap(label.into(), font.clone(), self.roles.tx)
            .size()
            .x;
        let start = target.center().x - (8.0 + 6.0 + width) / 2.0;
        let line = target.top() + 8.0 + 8.0;
        self.painter
            .circle_filled(pos2(start + 4.0, line), 4.0, dot(agent, &window.theme));
        let color = if on { self.roles.tx } else { self.roles.tx2 };
        self.text(
            pos2(start + 14.0, line),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
        let span = Rect::from_min_size(
            pos2(target.left() + 10.0, target.bottom() - 8.0 - 3.0),
            vec2(target.width() - 20.0, 3.0),
        );
        // The bar belongs to a figure: with none yet, there is no line to read.
        if let Some((used, tone)) = mini {
            self.bar(span, Some(used), self.fill(tone, agent, window));
        }
    }

    fn header(&self, top: f32, title: &str, panel: &Panel) -> f32 {
        let left = self.rect.left() + SIDE;
        let mut y = top + 4.0;
        self.text(
            pos2(left, y + 10.0),
            Align2::LEFT_CENTER,
            title,
            proportional(15.0),
            self.roles.tx,
        );
        y += 20.0;
        if let Some(updated) = &panel.updated {
            y += 2.0;
            self.text(
                pos2(left, y + LINE / 2.0),
                Align2::LEFT_CENTER,
                updated,
                proportional(12.0),
                self.roles.tx2,
            );
            y += LINE;
        }
        let notes = [
            (&panel.stale, self.roles.tx3),
            (&panel.failure, self.roles.block),
        ];
        for (note, color) in notes {
            if let Some(note) = note {
                y += 2.0;
                self.text(
                    pos2(left, y + LINE / 2.0),
                    Align2::LEFT_CENTER,
                    note,
                    proportional(12.0),
                    color,
                );
                y += LINE;
            }
        }
        y + SECTION
    }

    fn body(&self, top: f32, agent: Agent, panel: &Panel, window: &Window) -> f32 {
        let left = self.rect.left() + SIDE;
        let right = self.rect.right() - SIDE;
        let mut y = top + SECTION;
        match &panel.body {
            Body::Message { text, hint, tone } => {
                self.text(
                    pos2(left, y + LINE / 2.0),
                    Align2::LEFT_CENTER,
                    text,
                    proportional(13.0),
                    ink(*tone, self.roles, self.roles.tx),
                );
                y += LINE;
                if let Some(hint) = hint {
                    y += 4.0;
                    self.text(
                        pos2(left, y + LINE / 2.0),
                        Align2::LEFT_CENTER,
                        hint,
                        proportional(12.0),
                        self.roles.tx2,
                    );
                    y += LINE;
                }
            }
            Body::Windows(rows) => {
                for (index, row) in rows.iter().enumerate() {
                    if index > 0 {
                        y += BETWEEN;
                    }
                    self.text(
                        pos2(left, y + LINE / 2.0),
                        Align2::LEFT_CENTER,
                        &row.name,
                        proportional(13.0),
                        self.roles.tx,
                    );
                    y += LINE + GAP;
                    let span = Rect::from_min_max(pos2(left, y), pos2(right, y + BAR));
                    self.bar(span, row.used, self.fill(row.tone, agent, window));
                    y += BAR + GAP;
                    self.text(
                        pos2(left, y + LINE / 2.0),
                        Align2::LEFT_CENTER,
                        &row.used_text,
                        super::surface::font(),
                        ink(row.tone, self.roles, self.roles.tx),
                    );
                    if let Some(reset) = &row.reset {
                        self.text(
                            pos2(right, y + LINE / 2.0),
                            Align2::RIGHT_CENTER,
                            reset,
                            proportional(12.0),
                            self.roles.tx2,
                        );
                    }
                    y += LINE;
                    if let Some(pace) = &row.pace {
                        y += 4.0;
                        self.text(
                            pos2(left, y + LINE / 2.0),
                            Align2::LEFT_CENTER,
                            pace,
                            proportional(12.0),
                            self.roles.tx2,
                        );
                        y += LINE;
                    }
                }
            }
        }
        y + SECTION
    }

    /// «Open AI usage» as a menu row, with the chart the design gives it.
    fn footer(&self, row: Rect, hovered: bool) {
        if hovered {
            self.painter
                .rect_filled(row, crate::theme::metrics::RADIUS_CONTROL, self.roles.hover);
        }
        let x = row.left() + 10.0;
        let base = row.center().y + 5.0;
        let stroke = Stroke::new(1.5, self.roles.tx2);
        for (offset, height) in [(3.0, 5.0), (8.0, 10.0), (13.0, 7.0)] {
            self.painter.line_segment(
                [pos2(x + offset, base), pos2(x + offset, base - height)],
                stroke,
            );
        }
        self.text(
            pos2(x + 16.0 + 10.0, row.center().y),
            Align2::LEFT_CENTER,
            "Open AI usage",
            proportional(13.0),
            self.roles.tx,
        );
    }
}
