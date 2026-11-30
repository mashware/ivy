//! Saved documents cross into rendering only at a coherent begin-pass.
use super::Editor;
use crate::{Window, fonts::PreparedSelection, settings::Settings};
use eframe::egui;
use std::time::Instant;

#[derive(Default)]
pub(super) struct Application {
    pub family: Option<String>,
    consent_versions: [u64; 2],
    pending: Option<Pending>,
    pub saved_frame: Option<(u64, bool)>,
    prepared: usize,
    failed: usize,
    queued: usize,
    committed: usize,
    font_activations: usize,
}

struct Pending {
    usage_enable_intent: super::UsageEnableIntent,
    consent_versions: [u64; 2],
    preferences_only: bool,
    settings: Settings,
    font: Option<PreparedSelection>,
    queued_pass: Option<u64>,
}

/// Save explicit integration preferences through the same preserving transaction as Settings.
pub(crate) fn save_agent_preferences(
    window: &mut Window,
    enabled: crate::agent_signals::Enabled,
) -> Result<(), String> {
    let editor = &mut window.settings_editor;
    if editor.measuring {
        return Err("Measurement: configuration I/O is disabled.".into());
    }
    if editor.is_open() || editor.application.pending.is_some() {
        return Err("Close Settings and wait for pending settings to apply first.".into());
    }
    let path = super::super::path().ok_or("The configuration directory is unavailable.")?;
    let (mut store, text) = super::super::store::Store::open(path)?;
    let mut draft = super::super::document::Document::new(text);
    for (key, value) in [
        ("agent.claude.enabled", enabled.claude),
        ("agent.codex.enabled", enabled.codex),
        ("agent.opencode.enabled", enabled.opencode),
    ] {
        let field = draft
            .fields
            .iter_mut()
            .find(|f| f.key == key)
            .expect("integration field");
        field.value = value.to_string();
    }
    let text = draft.text();
    let (settings, _) = super::super::interpret(&text).map_err(|e| e.to_string())?;
    store.save(&text)?;
    editor.application.pending = Some(Pending {
        usage_enable_intent: Default::default(),
        consent_versions: editor.application.consent_versions,
        preferences_only: true,
        settings,
        font: None,
        queued_pass: None,
    });
    Ok(())
}

/// Remember the Board arrangement in the configuration file, preserving every other line.
///
/// Nothing is re-applied: the arrangement is already the one on screen. Why the file and not the
/// saved layout is D93's.
pub(crate) fn save_board_arrangement(
    window: &mut Window,
    arrangement: crate::settings::BoardArrangement,
) -> Result<(), String> {
    let Some(path) = window.board.remember_in.clone() else {
        return Ok(());
    };
    // Writing under an open Settings would make its next save see an outside change.
    let editor = &window.settings_editor;
    if editor.is_open() || editor.application.pending.is_some() {
        return Err("Settings is open or still applying a save".into());
    }
    let (mut store, text) = super::super::store::Store::open(path)?;
    let mut draft = super::super::document::Document::new(text);
    let field = draft
        .fields
        .iter_mut()
        .find(|f| f.key == "board.arrangement")
        .ok_or("the settings document has no board.arrangement field")?;
    field.value = arrangement.as_written().to_owned();
    store.save(&draft.text())
}

impl Editor {
    pub(crate) fn is_applying(&self) -> bool {
        self.application.pending.is_some()
    }
}

fn same_family(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => false,
    }
}

pub(super) fn save(editor: &mut Editor, fonts: &mut crate::fonts::Discoverer) -> bool {
    let started = Instant::now();
    let children_before = editor.timing.work;
    let result = prepare_and_save(editor, fonts);
    let children = editor.timing.work.saturating_sub(children_before);
    editor
        .timing
        .record_work(2, started.elapsed().saturating_sub(children));
    match result {
        Ok(()) => true,
        Err(error) => {
            editor.message = error;
            false
        }
    }
}

fn prepare_and_save(
    editor: &mut Editor,
    fonts: &mut crate::fonts::Discoverer,
) -> Result<(), String> {
    if editor.measuring {
        return Err("Measurement: configuration I/O is disabled.".into());
    }
    let draft = editor.draft.as_ref().ok_or("Settings is not open.")?;
    if !draft.errors().is_empty() {
        return Err("Correct the invalid settings before saving.".into());
    }
    if editor.store.is_none() {
        return Err("This configuration cannot be saved through Settings.".into());
    }
    let text = draft.text();
    let (settings, _) = super::super::interpret(&text).map_err(|e| e.to_string())?;
    let font = if same_family(
        editor.application.family.as_deref(),
        settings.font.as_deref(),
    ) {
        None
    } else {
        let started = Instant::now();
        editor.application.prepared += 1;
        let prepared = PreparedSelection::prepare(fonts, settings.font.as_deref());
        editor.timing.record_work(5, started.elapsed());
        match prepared {
            Ok(prepared) => Some(prepared),
            Err(error) => {
                editor.application.failed += 1;
                return Err(match error {
                    crate::fonts::SelectionError::NotInstalled => {
                        "The selected font is not installed.".into()
                    }
                    crate::fonts::SelectionError::Unusable => {
                        "The selected font's files cannot be read.".into()
                    }
                    crate::fonts::SelectionError::NoFontsOnTheMachine => {
                        "No system fonts are available.".into()
                    }
                });
            }
        }
    };
    editor
        .store
        .as_mut()
        .expect("checked the store")
        .save(&text)?;
    editor.saved_startup_restore = Some(settings.startup_restore);
    editor.application.pending = Some(Pending {
        usage_enable_intent: std::mem::take(&mut editor.usage_enable_intent),
        consent_versions: editor.application.consent_versions,
        preferences_only: false,
        settings,
        font,
        queued_pass: None,
    });
    editor.message = "Saved. Applying settings...".into();
    Ok(())
}

/// Called before CellMetrics; a callback in the queuing pass is not a new begin-pass.
pub(crate) fn begin_pass(window: &mut Window, ctx: &egui::Context) {
    window.settings_editor.application.consent_versions =
        crate::usage::consent_versions(&window.usage);
    if !window.settings_editor.enabled {
        return;
    }
    if window.settings_editor.probe.is_some() {
        let probe_started = Instant::now();
        let children_before = window.settings_editor.timing.work;
        run_probe(window, ctx);
        let children = window
            .settings_editor
            .timing
            .work
            .saturating_sub(children_before);
        window
            .settings_editor
            .timing
            .record_work(8, probe_started.elapsed().saturating_sub(children));
    }
    let started = Instant::now();
    let ready = window
        .settings_editor
        .application
        .pending
        .as_ref()
        .is_some_and(|p| {
            p.queued_pass
                .is_some_and(|queued| queued < ctx.cumulative_pass_nr())
        });
    window
        .settings_editor
        .timing
        .record_work(4, started.elapsed());
    if ready {
        let started = Instant::now();
        let pending = window
            .settings_editor
            .application
            .pending
            .take()
            .expect("ready outcome");
        if let Some(font) = pending.font {
            font.activate(&mut window.discoverer);
            window.settings_editor.application.font_activations += 1;
        }
        if pending.preferences_only {
            window.chrome.agent_preferences = crate::agent_signals::Enabled {
                claude: pending.settings.agent_claude,
                codex: pending.settings.agent_codex,
                opencode: pending.settings.agent_opencode,
            };
        } else {
            pending.settings.apply_to(window);
            crate::usage::apply_consent_intent(
                &mut window.usage,
                pending.usage_enable_intent,
                pending.consent_versions,
            );
            window.settings_editor.application.family = pending.settings.font;
        }
        window.settings_editor.application.committed += 1;
        window.settings_editor.message = if window.settings_editor.measuring {
            "Transient settings applied; configuration I/O remains disabled."
        } else {
            "Saved and applied."
        }
        .into();
        // The next logic round must announce the grid this UI pass is about to measure, even idle.
        ctx.request_repaint();
        window
            .settings_editor
            .timing
            .record_work(6, started.elapsed());
    }
    window.timed_separately += window.settings_editor.take_cost();
}

/// Finish ordinary fallback discovery before the final selected-family definitions are queued.
pub(crate) fn resolve_fonts(window: &mut Window, ctx: &egui::Context) {
    let started = Instant::now();
    let round = window.discoverer.resolve(ctx);
    if round.did_work() {
        let cost = started.elapsed();
        window.timed_separately += cost;
        window
            .discovery
            .record(cost, round.searched, round.registered);
    }
    let Some(pending) = window.settings_editor.application.pending.as_mut() else {
        return;
    };
    if pending.queued_pass.is_some() {
        return;
    }
    let started = Instant::now();
    if let Some(font) = &pending.font {
        font.queue(&window.discoverer, ctx);
        window.settings_editor.application.queued += 1;
    }
    pending.queued_pass = Some(ctx.cumulative_pass_nr());
    ctx.request_repaint();
    window
        .settings_editor
        .timing
        .record_work(5, started.elapsed());
    window.timed_separately += window.settings_editor.take_cost();
}

pub(super) fn publish(
    application: &Application,
    to: &mut dyn std::io::Write,
) -> std::io::Result<()> {
    writeln!(
        to,
        "settings runtime: prepared={}, failed={}, font requests={}, font activations={}, commits={}",
        application.prepared,
        application.failed,
        application.queued,
        application.font_activations,
        application.committed
    )
}
fn prepare_probe(
    window: &mut Window,
    probe: &mut super::probe::Probe,
    category: usize,
    name: Option<&str>,
) -> Result<PreparedSelection, crate::fonts::SelectionError> {
    let started = Instant::now();
    let result = PreparedSelection::prepare(&mut window.discoverer, name);
    let elapsed = started.elapsed();
    probe.preparation[category] = Some(elapsed);
    window.settings_editor.timing.record_work(5, elapsed);
    result
}

/// A mixed whole-frame probe; font-engine work is not given an invented isolated duration.
fn run_probe(window: &mut Window, ctx: &egui::Context) {
    let Some(mut probe) = window.settings_editor.probe.take() else {
        return;
    };
    if ctx.cumulative_frame_nr() < 3 || window.settings_editor.application.pending.is_some() {
        window.settings_editor.probe = Some(probe);
        return;
    }
    let panes: Vec<_> = window
        .all_panes()
        .map(|p| (p.name, p.screen.size(), p.measured))
        .collect();
    if panes.len() != 4 || panes.iter().any(|(_, actual, measured)| actual != measured) {
        window.settings_editor.probe = Some(probe);
        return;
    }
    let background = egui::Color32::from_rgb(7, 31, 53);
    let mut settings = Settings {
        blink: Some(false),
        ..Settings::default()
    };
    settings.colors.background = Some(background);
    let mut font = None;
    match probe.stage {
        0 => {
            probe.baseline = Some(panes.iter().map(|(id, size, _)| (*id, *size)).collect());
            if probe.family.is_none() {
                probe.family = std::env::var("MEASURE_SETTINGS_FAMILY")
                    .ok()
                    .filter(|s| !s.is_empty());
            }
        }
        1 => {
            probe.color = window.theme.background() == background;
            if !probe.color {
                window.settings_editor.probe = Some(probe);
                return;
            }
            settings.font_size = Some(22.0);
        }
        2 => {
            probe.observed = panes.len();
            probe.changed = panes
                .iter()
                .filter(|(id, size, _)| {
                    probe
                        .baseline
                        .as_ref()
                        .and_then(|b| b.get(id))
                        .is_some_and(|old| old != size)
                })
                .count();
            if probe.changed != 4 {
                window.settings_editor.probe = Some(probe);
                return;
            }
            settings.font_size = Some(22.0);
            // Separate negative preparation from the cold requested-family preparation.
            window.settings_editor.application.prepared += 1;
            let bogus = "ivy-probe-no-such-family-67184";
            probe.failure = prepare_probe(window, &mut probe, 0, Some(bogus)).is_err();
            if probe.failure {
                window.settings_editor.application.failed += 1;
            }
            let Some(family) = probe.family.clone() else {
                probe.stage = 255;
                window.settings_editor.probe = Some(probe);
                return;
            };
            window.settings_editor.application.prepared += 1;
            match prepare_probe(window, &mut probe, 1, Some(&family)) {
                Ok(value) => {
                    probe.family = value.chosen_name();
                    font = Some(value);
                    settings.font = probe.family.clone();
                }
                Err(_) => {
                    window.settings_editor.application.failed += 1;
                    probe.stage = 255;
                    window.settings_editor.probe = Some(probe);
                    return;
                }
            }
        }
        3 | 6 => {
            let Some(family) = probe.family.clone() else {
                window.settings_editor.probe = Some(probe);
                return;
            };
            let active = ctx.fonts_mut(|fonts| {
                let first = fonts
                    .definitions()
                    .families
                    .get(&egui::FontFamily::Monospace)
                    .and_then(|f| f.first())
                    .cloned();
                let galley = fonts.layout_no_wrap(
                    "Mm".into(),
                    egui::FontId::monospace(22.0),
                    egui::Color32::WHITE,
                );
                first.is_some_and(|f| f.eq_ignore_ascii_case(&format!("chosen:{family}")))
                    && galley.size().x > 0.0
            });
            if !active {
                window.settings_editor.probe = Some(probe);
                return;
            }
            if probe.stage == 3 {
                probe.font_active = true;
            } else {
                probe.warm = true;
                window.settings_editor.probe = Some(probe);
                return;
            }
            settings.font_size = Some(22.0);
            settings.font = Some(family);
        }
        4 => {
            // No queue or preparation was needed for the unchanged-family commit.
            probe.unchanged = window.settings_editor.application.queued == 1;
            if !probe.unchanged {
                window.settings_editor.probe = Some(probe);
                return;
            }
            settings.font_size = Some(22.0);
            window.settings_editor.application.prepared += 1;
            font = prepare_probe(window, &mut probe, 2, None).ok();
        }
        5 => {
            probe.reset = ctx.fonts_mut(|fonts| {
                let first = fonts
                    .definitions()
                    .families
                    .get(&egui::FontFamily::Monospace)
                    .and_then(|f| f.first())
                    .cloned();
                let galley = fonts.layout_no_wrap(
                    "Mm".into(),
                    egui::FontId::monospace(22.0),
                    egui::Color32::WHITE,
                );
                first.is_some_and(|f| !f.starts_with("chosen:")) && galley.size().x > 0.0
            });
            if !probe.reset {
                window.settings_editor.probe = Some(probe);
                return;
            }
            settings.font_size = Some(22.0);
            let family = probe.family.clone().expect("font was previously selected");
            window.settings_editor.application.prepared += 1;
            match prepare_probe(window, &mut probe, 3, Some(&family)) {
                Ok(value) => {
                    probe.family = value.chosen_name();
                    font = Some(value);
                    settings.font = probe.family.clone();
                }
                Err(_) => {
                    window.settings_editor.application.failed += 1;
                    probe.stage = 255;
                    window.settings_editor.probe = Some(probe);
                    return;
                }
            }
        }
        _ => {
            window.settings_editor.probe = Some(probe);
            return;
        }
    }
    probe.stage += 1;
    window.settings_editor.application.pending = Some(Pending {
        usage_enable_intent: Default::default(),
        consent_versions: crate::usage::consent_versions(&window.usage),
        preferences_only: false,
        settings,
        font,
        queued_pass: None,
    });
    window.settings_editor.probe = Some(probe);
    ctx.request_repaint();
}

#[cfg(all(test, unix))]
pub(crate) use tests::reference_apply_report;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{area_of, one_frame_in, window_of_tabs};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct File(PathBuf);
    impl File {
        fn new(text: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "runtime-settings-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::write(&path, text).unwrap();
            Self(path)
        }
        fn read(&self) -> String {
            fs::read_to_string(&self.0).unwrap()
        }
    }
    impl Drop for File {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    fn window(file: &File) -> Window {
        let mut window = window_of_tabs([["sleep 30", "sleep 30"], ["sleep 30", "sleep 30"]]);
        window.settings_editor = Editor::resolved(crate::settings::Entry::Normal, None);
        window.settings_editor.open(Some(file.0.clone()));
        window.discoverer = crate::fonts::fixture_discoverer();
        window
    }
    fn set(window: &mut Window, key: &str, value: &str) {
        window
            .settings_editor
            .draft
            .as_mut()
            .unwrap()
            .fields
            .iter_mut()
            .find(|field| field.key == key)
            .unwrap()
            .value = value.into();
    }
    fn frame(window: &mut Window, ctx: &egui::Context) {
        one_frame_in(window, ctx, area_of(1200.0), Vec::new());
    }
    fn save(window: &mut Window) {
        window.settings_editor.save(&mut window.discoverer);
    }
    fn metrics(ctx: &egui::Context) -> egui::Vec2 {
        ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(
                    "M".into(),
                    egui::FontId::monospace(14.0),
                    egui::Color32::WHITE,
                )
                .size()
        })
    }
    fn admission(
        window: &mut Window,
        ctx: &egui::Context,
        count: &std::sync::atomic::AtomicUsize,
    ) -> (usize, bool) {
        let client = crate::usage::source_admission(&mut window.usage, ctx);
        (count.load(Ordering::Relaxed), client)
    }
    #[test]
    fn usage_saved_grants_cross_committed_pass_and_restart_exactly() {
        for (sign_in, client) in [(false, false), (true, false), (false, true), (true, true)] {
            let file = File::new("# keep\n");
            let ctx = egui::Context::default();
            crate::fonts::install_bundled(&ctx);
            let mut window = window(&file);
            let count = crate::usage::source_fixture(&mut window.usage);
            frame(&mut window, &ctx);
            assert_eq!(admission(&mut window, &ctx, &count), (0, false));
            set(
                &mut window,
                "usage.codex.sign_in",
                if sign_in { "on" } else { "off" },
            );
            set(
                &mut window,
                "usage.codex.client",
                if client { "on" } else { "off" },
            );
            assert!(window.settings_editor.save(&mut window.discoverer));
            assert_eq!(admission(&mut window, &ctx, &count), (0, false));
            frame(&mut window, &ctx);
            assert_eq!(
                admission(&mut window, &ctx, &count),
                (0, false),
                "queueing is not a committed pass"
            );
            frame(&mut window, &ctx);
            let expected = (
                usize::from(sign_in),
                client && cfg!(all(target_os = "linux", target_arch = "x86_64")),
            );
            assert_eq!(admission(&mut window, &ctx, &count), expected);
            let text = file.read();
            assert!(text.starts_with("# keep\n"));
            let (saved, _) = crate::settings::interpret(&text).unwrap();
            let mut restarted = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
            let reads = crate::usage::source_fixture(&mut restarted.usage);
            saved.apply_to(&mut restarted);
            assert_eq!(admission(&mut restarted, &ctx, &reads), expected);
        }
    }
    #[test]
    fn usage_cancel_and_failed_save_never_admit_sources() {
        let file = File::new("usage.codex.sign_in=off\nusage.codex.client=off\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        let count = crate::usage::source_fixture(&mut window.usage);
        frame(&mut window, &ctx);
        set(&mut window, "usage.codex.sign_in", "on");
        set(&mut window, "usage.codex.client", "on");
        window.settings_editor.usage_enable_intent = super::super::UsageEnableIntent {
            sign_in: true,
            client: true,
        };
        one_frame_in(
            &mut window,
            &ctx,
            area_of(1200.0),
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        frame(&mut window, &ctx);
        assert_eq!(admission(&mut window, &ctx, &count), (0, false));
        assert_eq!(
            file.read(),
            "usage.codex.sign_in=off\nusage.codex.client=off\n"
        );
        window.settings_editor.open(Some(file.0.clone()));
        set(&mut window, "usage.codex.sign_in", "on");
        set(&mut window, "usage.codex.client", "on");
        fs::write(&file.0, "# outside edit\n").unwrap();
        let saved = window.settings_editor.save(&mut window.discoverer);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert_eq!(admission(&mut window, &ctx, &count), (0, false));
        assert!(!saved);
        assert_eq!(file.read(), "# outside edit\n");
    }
    #[test]
    fn usage_queued_enable_cannot_undo_later_revoke_but_later_saved_enable_can() {
        let file = File::new("usage.codex.sign_in=on\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        let count = crate::usage::source_fixture(&mut window.usage);
        frame(&mut window, &ctx);
        window.settings_editor.usage_enable_intent.sign_in = true;
        assert!(window.settings_editor.save(&mut window.discoverer));
        crate::usage::revoke_sign_in(&mut window);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert_eq!(
            admission(&mut window, &ctx, &count).0,
            0,
            "older saved enable must not undo newer revoke"
        );
        set(&mut window, "usage.bar.percent", "left");
        assert!(window.settings_editor.save(&mut window.discoverer));
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert_eq!(
            admission(&mut window, &ctx, &count).0,
            0,
            "unrelated Save must retain failed-persistence revocation"
        );
        window.settings_editor.usage_enable_intent.sign_in = true;
        assert!(window.settings_editor.save(&mut window.discoverer));
        assert_eq!(admission(&mut window, &ctx, &count).0, 0);
        frame(&mut window, &ctx);
        assert_eq!(admission(&mut window, &ctx, &count).0, 0);
        frame(&mut window, &ctx);
        assert_eq!(
            admission(&mut window, &ctx, &count).0,
            1,
            "later explicit saved enable must start a fake-adapter read"
        );
    }
    #[test]
    fn gentle_save_cancel_and_reset_change_only_the_saved_preference() {
        let file = File::new("# retain\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        let _output = crate::tests::isolate_output(&mut window);
        assert!(!window.gentle_enabled);
        set(&mut window, "gentle.enabled", "on");
        frame(&mut window, &ctx);
        assert!(!window.gentle_enabled);
        assert_eq!(file.read(), "# retain\n");
        save(&mut window);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert!(window.gentle_enabled);
        assert!(file.read().contains("gentle.enabled = on"));
        set(&mut window, "gentle.enabled", "off");
        one_frame_in(
            &mut window,
            &ctx,
            area_of(1200.0),
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        frame(&mut window, &ctx);
        assert!(window.gentle_enabled);
        assert!(file.read().contains("gentle.enabled = on"));
        window.settings_editor.open(Some(file.0.clone()));
        window.settings_editor.draft.as_mut().unwrap().defaults();
        save(&mut window);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert!(!window.gentle_enabled);
    }

    #[test]
    fn ligatures_save_cancel_and_reset_preserve_programs_grid_and_lazy_fonts() {
        let file = File::new("# retain\nsize=14\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        let _output = crate::tests::isolate_output(&mut window);
        window.discoverer = crate::fonts::Discoverer::default();
        window.tabs[0]
            .panes_mut()
            .into_iter()
            .next()
            .unwrap()
            .screen
            .advance(b"a!=b=>c");
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        let before: Vec<_> = window
            .all_panes()
            .map(|p| (p.name, p.screen.size()))
            .collect();
        assert!(!window.ligatures);
        assert_eq!(window.discoverer.ligature_cost().eligible_runs, 0);
        set(&mut window, "font.ligatures", "on");
        frame(&mut window, &ctx);
        assert!(!window.ligatures, "a draft must not affect live drawing");
        assert_eq!(file.read(), "# retain\nsize=14\n");
        save(&mut window);
        assert!(!window.ligatures, "Save waits for the coherent begin-pass");
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert!(window.ligatures, "Save must enable live ligature drawing");
        assert!(
            window.discoverer.ligature_cost().eligible_runs > 0,
            "the saved preference must reach actual console painting"
        );
        assert!(
            window.discoverer.ligature_cost().fallback_runs > 0,
            "no chosen font must retain normal drawing without discovery"
        );
        assert!(file.read().contains("font.ligatures = on"));
        assert!(!window.discoverer.has_searched_the_machine());
        assert_eq!(window.settings_editor.application.prepared, 0);
        assert_eq!(window.settings_editor.application.font_activations, 0);
        set(&mut window, "font.ligatures", "off");
        one_frame_in(
            &mut window,
            &ctx,
            area_of(1200.0),
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        frame(&mut window, &ctx);
        assert!(!window.settings_editor.is_open());
        assert!(window.ligatures, "Cancel must retain saved live drawing");
        assert!(file.read().contains("font.ligatures = on"));
        window.settings_editor.open(Some(file.0.clone()));
        window.settings_editor.draft.as_mut().unwrap().defaults();
        assert!(window.ligatures, "reset is staged until Save");
        save(&mut window);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert!(!window.ligatures, "reset must disable live drawing");
        assert_eq!(file.read(), "# retain\nversion=2\n");
        let after_reset = window.discoverer.ligature_cost().eligible_runs;
        frame(&mut window, &ctx);
        assert_eq!(
            window.discoverer.ligature_cost().eligible_runs,
            after_reset,
            "off must stop ligature processing in the painter"
        );
        assert!(!window.discoverer.has_searched_the_machine());
        assert_eq!(
            before,
            window
                .all_panes()
                .map(|p| (p.name, p.screen.size()))
                .collect::<Vec<_>>()
        );
        assert!(window.all_panes().all(|p| p.pty.ending().is_none()));
    }

    #[test]
    fn title_sizes_save_apply_and_cancel_independently() {
        let file = File::new("# preserved\npane.title_size=12\ntab.label_size=12\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        frame(&mut window, &ctx);
        let original = file.read();
        assert_eq!(
            original,
            "# preserved\npane.title_size=12\ntab.label_size=12\n"
        );
        set(&mut window, "pane.title_size", "18");
        set(&mut window, "tab.label_size", "7.5");
        save(&mut window);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert_eq!(window.chrome.title_sizes.pane_size(), 24.0);
        assert_eq!(window.chrome.title_sizes.tab_size(), 10.0);
        let saved = file.read();
        assert!(saved.contains("# preserved"));
        let (reopened, _) = crate::settings::interpret(&saved).unwrap();
        assert_eq!(reopened.pane_title_size, Some(24.0));
        assert_eq!(reopened.tab_label_size, Some(10.0));
        set(&mut window, "pane.title_size", "22.5");
        one_frame_in(
            &mut window,
            &ctx,
            area_of(1200.0),
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        frame(&mut window, &ctx);
        assert_eq!(file.read(), saved);
        assert_eq!(window.chrome.title_sizes.pane_size(), 24.0);
        assert_eq!(window.chrome.title_sizes.tab_size(), 10.0);
    }

    #[test]
    fn repeated_save_in_the_same_frame_preserves_success_and_next_frame_checks_conflicts() {
        let file = File::new("size=14\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        frame(&mut window, &ctx);
        set(&mut window, "size", "18");
        window
            .settings_editor
            .save_in_frame(&mut window.discoverer, &ctx);
        assert_eq!(
            crate::settings::interpret(&file.read())
                .unwrap()
                .0
                .font_size,
            Some(24.0)
        );
        fs::write(&file.0, "size=19\n").unwrap();
        window
            .settings_editor
            .save_in_frame(&mut window.discoverer, &ctx);
        assert_eq!(
            window.settings_editor.message,
            "Saved. Applying settings..."
        );
        assert_eq!(file.read(), "size=19\n");
        frame(&mut window, &ctx);
        window
            .settings_editor
            .save_in_frame(&mut window.discoverer, &ctx);
        assert!(window.settings_editor.message.contains("changed outside"));
        assert_eq!(file.read(), "size=19\n");
        frame(&mut window, &ctx);
        assert_eq!(window.font_size, 24.0);
        assert_eq!(window.settings_editor.application.committed, 1);
    }
    #[test]
    fn failed_save_remains_failed_during_the_same_frame() {
        let file = File::new("size=14\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        frame(&mut window, &ctx);
        set(&mut window, "size", "invalid");
        assert!(
            !window
                .settings_editor
                .save_in_frame(&mut window.discoverer, &ctx)
        );
        set(&mut window, "size", "18");
        assert!(
            !window
                .settings_editor
                .save_in_frame(&mut window.discoverer, &ctx)
        );
        assert_eq!(file.read(), "size=14\n");
        assert!(window.settings_editor.draft.is_some());
    }
    #[test]
    fn closing_after_saved_font_discards_later_edits_but_keeps_pending_activation() {
        let file = File::new("size=14\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        frame(&mut window, &ctx);
        let builtin = metrics(&ctx);
        set(&mut window, "font", "Ubuntu");
        set(&mut window, "size", "18");
        save(&mut window);
        let saved = file.read();
        set(&mut window, "size", "24");
        one_frame_in(
            &mut window,
            &ctx,
            area_of(1200.0),
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!window.settings_editor.is_open());
        assert_ne!(window.font_size, 24.0);
        assert_eq!(metrics(&ctx), builtin);
        frame(&mut window, &ctx);
        assert_eq!(file.read(), saved);
        assert_eq!(window.font_size, 24.0);
        assert_ne!(metrics(&ctx), builtin);
        assert_eq!(
            window.settings_editor.application.family.as_deref(),
            Some("Ubuntu")
        );
        assert_eq!(window.settings_editor.application.committed, 1);
    }
    #[test]
    fn save_commits_once_after_the_next_begin_pass_and_resizes_all_quiet_consoles() {
        let file = File::new("size=14\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        for tab in &mut window.tabs {
            for pane in tab.panes_mut() {
                let panel = crate::PanelDir::create().expect("panel identity fixture");
                fs::write(
                    panel.path().join("panel.json"),
                    r#"{"attention":"wait","lines":["published before Save"]}"#,
                )
                .unwrap();
                pane.panel_state.refresh(panel.path());
                pane.panel = Some(panel);
                for n in 0..80 {
                    pane.screen.advance(format!("history-{n}\r\n").as_bytes());
                }
            }
        }
        let before: Vec<_> = window
            .tabs
            .iter()
            .flat_map(|tab| tab.panes())
            .map(|pane| {
                (
                    pane.name,
                    pane.screen.size(),
                    pane.panel.as_ref().unwrap().path().to_path_buf(),
                    pane.panel_state
                        .attention(std::time::SystemTime::now())
                        .unwrap(),
                )
            })
            .collect();
        set(&mut window, "size", "21");
        save(&mut window);
        assert_eq!(window.settings_editor.application.committed, 0);
        assert_ne!(window.font_size, 28.0);
        frame(&mut window, &ctx);
        assert_eq!(window.settings_editor.application.committed, 0);
        frame(&mut window, &ctx);
        assert_eq!(window.settings_editor.application.committed, 1);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert_eq!(window.settings_editor.application.committed, 1);
        for ((name, old, panel_path, claim), pane) in before
            .iter()
            .zip(window.tabs.iter().flat_map(|tab| tab.panes()))
        {
            assert_eq!(*name, pane.name);
            assert_eq!(pane.panel.as_ref().unwrap().path(), panel_path);
            assert_eq!(
                pane.panel_state.attention(std::time::SystemTime::now()),
                Some(*claim)
            );
            assert!(
                fs::read_to_string(panel_path.join("panel.json"))
                    .unwrap()
                    .contains("published before Save")
            );
            assert!(pane.pty.ending().is_none(), "program output has not ended");
            assert!(pane.screen.scrollback_text().contains("history-0"));
            let new = pane.screen.size();
            assert!(
                new.cols < old.cols && new.rows < old.rows,
                "{old:?} -> {new:?}"
            );
        }
        assert_eq!(
            crate::settings::interpret(&file.read())
                .unwrap()
                .0
                .font_size,
            Some(28.0)
        );
    }
    #[test]
    fn failed_font_preparation_and_external_conflict_preserve_file_runtime_and_draft() {
        let file = File::new("size=14\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        frame(&mut window, &ctx);
        let before = window.font_size;
        set(&mut window, "size", "15");
        set(&mut window, "font", "Missing fixture");
        save(&mut window);
        assert!(window.settings_editor.message.contains("not installed"));
        assert_eq!(file.read(), "size=14\n");
        assert_eq!(window.font_size, before);
        assert!(
            window
                .settings_editor
                .draft
                .as_ref()
                .unwrap()
                .text()
                .contains("Missing fixture")
        );
        set(&mut window, "font", "Ubuntu");
        fs::write(&file.0, "size=19\n").unwrap();
        save(&mut window);
        assert!(window.settings_editor.message.contains("changed outside"));
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert_eq!(file.read(), "size=19\n");
        assert_eq!(window.font_size, before);
        assert_eq!(window.settings_editor.application.committed, 0);
        assert!(
            window
                .settings_editor
                .draft
                .as_ref()
                .unwrap()
                .text()
                .contains("Ubuntu")
        );
    }
    #[test]
    fn selected_fixture_changes_real_metrics_and_defaults_restore_them() {
        let file = File::new("");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        frame(&mut window, &ctx);
        let builtin = metrics(&ctx);
        set(&mut window, "font", "Ubuntu");
        save(&mut window);
        frame(&mut window, &ctx);
        assert_eq!(metrics(&ctx), builtin);
        frame(&mut window, &ctx);
        assert_ne!(metrics(&ctx), builtin);
        window.settings_editor.draft.as_mut().unwrap().defaults();
        save(&mut window);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert_eq!(metrics(&ctx), builtin);
        assert_eq!(window.settings_editor.application.committed, 2);
    }
    #[test]
    fn unchanged_missing_startup_family_does_not_block_unrelated_save() {
        let file = File::new("font=Missing fixture\nsize=14\n");
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let mut window = window(&file);
        window.settings_editor.application.family = Some("Missing fixture".into());
        frame(&mut window, &ctx);
        set(&mut window, "size", "15");
        save(&mut window);
        assert_eq!(window.settings_editor.application.prepared, 0);
        frame(&mut window, &ctx);
        frame(&mut window, &ctx);
        assert_eq!(window.font_size, 20.0);
        assert_eq!(window.settings_editor.application.committed, 1);
        assert!(file.read().contains("font=Missing fixture"));
    }
    #[test]
    fn transient_probe_observes_all_stages_without_touching_configuration() {
        let _ = reference_apply_report();
    }

    pub(crate) fn reference_apply_report() -> String {
        let file = File::new("# unchanged\nsize=14\n");
        let mut window = window(&file);
        window.settings_editor = Editor::resolved(crate::settings::Entry::Measuring, Some("apply"));
        window.settings_editor.probe.as_mut().unwrap().family = Some("Ubuntu".into());
        crate::settings::to_use(crate::settings::Entry::Measuring, None)
            .0
            .apply_to(&mut window);
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        for _ in 0..32 {
            frame(&mut window, &ctx);
            assert_eq!(
                window.blink.ceiling,
                Some(false),
                "every probe stage retains the measurement veto"
            );
        }
        assert!(!window.settings_editor.message.contains("Saved"));
        assert_eq!(window.settings_editor.application.font_activations, 3);
        let app = &window.settings_editor.application;
        assert_eq!(
            (app.prepared, app.failed, app.queued, app.committed),
            (4, 1, 3, 6)
        );
        let probe = window.settings_editor.probe.as_ref().unwrap();
        assert!(
            probe.color
                && probe.font_active
                && probe.unchanged
                && probe.reset
                && probe.warm
                && probe.failure
        );
        assert_eq!((probe.changed, probe.observed), (4, 4));
        assert_eq!(file.read(), "# unchanged\nsize=14\n");
        assert!(window.settings_editor.store.is_none());
        let mut report = Vec::new();
        window.settings_editor.publish(&mut report).unwrap();
        let report = String::from_utf8(report).unwrap();
        assert!(report.contains("settings persistence: vetoed"));
        report
    }
}
