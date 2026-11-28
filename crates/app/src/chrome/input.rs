//! Pointer ownership and event filtering for the title bar and its non-modal allowance summary.
use crate::Window;
use eframe::egui::{self, Rect, Vec2, ViewportCommand};

/// Claim gestures before console dispatch, retaining the keyboard contract of the owning surface.
pub(super) fn claim(
    window: &mut Window,
    ui: &egui::Ui,
    geometry: &super::strip::Strip,
    tabs: Option<Rect>,
    menu_rect: Rect,
    maximized: bool,
    task_owned: bool,
) -> bool {
    let ctx = ui.ctx().clone();
    let row = geometry.row;
    let area = ui.max_rect();
    let summary = crate::usage::chip_summary(&window.usage);
    let frame = ctx.cumulative_frame_nr();
    let summary_captured = window.chrome.summary_held || window.chrome.summary_frame == Some(frame);
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let chip = geometry
        .chip
        .map(|slot| crate::usage::chip_rect(&window.usage, slot));
    let over_chip = pointer.is_some_and(|p| chip.is_some_and(|rect| rect.contains(p)));
    let over = pointer.is_some_and(|p| {
        (row.contains(p) && !tabs.is_some_and(|tabs| tabs.contains(p)) && !over_chip)
            || (window.chrome.menu && menu_rect.contains(p))
    });
    let over_summary =
        over_chip || pointer.is_some_and(|p| summary.is_some_and(|rect| rect.contains(p)));
    if summary.is_some()
        && ctx.input(|i| i.pointer.primary_pressed())
        && !pointer.is_some_and(|p| {
            summary.is_some_and(|summary| summary.contains(p))
                || chip.is_some_and(|chip| chip.contains(p))
        })
    {
        crate::usage::close_summary(&mut window.usage);
    }
    let gesture = ctx.input(|i| {
        i.pointer.any_pressed() || i.pointer.any_released() || i.smooth_scroll_delta != Vec2::ZERO
    });
    let edge = pointer.and_then(|p| super::resize_direction(area, p));
    if !cfg!(target_os = "macos")
        && ui.is_enabled()
        && !maximized
        && !window.settings_editor.is_open()
        && !task_owned
        && let Some(edge) = edge
        && ctx.input(|i| i.pointer.primary_pressed())
    {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(edge));
    }
    let menu_owned = window.chrome.menu;
    if menu_owned
        && (ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || (ctx.input(|i| i.pointer.primary_pressed()) && !over))
    {
        window.chrome.menu = false;
    }
    let chrome_owned = task_owned
        || window.chrome.dialogs_block_input(&ctx)
        || window.usage.blocks(&ctx)
        || menu_owned
        || ((over || edge.is_some()) && gesture && !summary_captured)
        || window.chrome.held
        || window.chrome.blocked_frame == Some(frame);
    let summary_owned = (over_summary && gesture) || summary_captured;
    if summary_owned {
        window.chrome.summary_frame = Some(frame);
        window.chrome.summary_held = ctx.input(|i| i.focused && i.pointer.any_down());
    }
    let owned = chrome_owned || summary_owned;
    if chrome_owned {
        window.chrome.blocked_frame = Some(frame);
        window.chrome.held = ctx.input(|i| i.focused && i.pointer.any_down());
        window.header_input.block_for_settings(frame);
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                matches!(
                    e,
                    egui::Event::ModifiersChanged(_)
                        | egui::Event::WindowFocused(_)
                        | egui::Event::PointerButton { pressed: false, .. }
                )
            })
        });
    } else if summary_owned {
        // D134 keeps the chip and its summary non-modal: their gestures cannot claim the keys.
        window.header_input.block_for_settings(frame);
        ctx.input_mut(|i| {
            i.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::PointerMoved(_)
                        | egui::Event::MouseMoved(_)
                        | egui::Event::PointerGone
                        | egui::Event::PointerButton { pressed: true, .. }
                        | egui::Event::MouseWheel { .. }
                        | egui::Event::Zoom(_)
                        | egui::Event::Rotate(_)
                        | egui::Event::Touch { .. }
                )
            });
        });
    }
    owned
}
