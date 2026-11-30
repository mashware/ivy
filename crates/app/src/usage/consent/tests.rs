use super::*;
use crate::settings::editor::UsageEnableIntent;
use eframe::egui;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
pub(super) fn stub(view: &mut View) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let cloned = Arc::clone(&count);
    view.oauth.codex.stub_without_consent(move |_| {
        cloned.fetch_add(1, Ordering::Relaxed);
        super::super::oauth::Outcome {
            owner: None,
            result: Ok(None),
        }
    });
    view.allowances.stub_for_test();
    count
}
#[test]
fn startup_grants_admit_only_the_exact_source_and_measurement_admits_neither() {
    let ctx = egui::Context::default();
    for sign_in in [false, true] {
        for client in [false, true] {
            let mut view = View::default();
            let count = stub(&mut view);
            configure(
                &mut view,
                Usage {
                    codex_sign_in: sign_in,
                    codex_client: client,
                    ..Default::default()
                },
            );
            view.oauth
                .begin_pass_shown(&ctx, std::time::Instant::now(), [true, true]);
            view.oauth.codex.wait_for_reply();
            assert_eq!(count.load(Ordering::Relaxed), usize::from(sign_in));
            view.allowances.tick(&ctx, std::time::Instant::now(), true);
            assert_eq!(
                view.allowances.polling(),
                client && super::super::allowances::SUPPORTED_PLATFORM
            );
        }
    }
    let mut view = View {
        measuring: true,
        ..View::default()
    };
    let count = stub(&mut view);
    configure(
        &mut view,
        Usage {
            codex_sign_in: true,
            codex_client: true,
            ..Default::default()
        },
    );
    view.oauth
        .begin_pass_shown(&ctx, std::time::Instant::now(), [true, true]);
    view.oauth.codex.wait_for_reply();
    view.allowances.tick(&ctx, std::time::Instant::now(), true);
    assert_eq!(count.load(Ordering::Relaxed), 0);
    assert!(!view.allowances.polling());
}
#[test]
fn failed_disable_save_and_older_enable_never_regrant_on_unrelated_apply() {
    let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
    let count = stub(&mut window.usage);
    let preferences = Usage {
        codex_sign_in: true,
        ..Default::default()
    };
    configure(&mut window.usage, preferences);
    let before = versions(&window.usage);
    // No test save path: emulate an unavailable configuration without touching real settings.
    change(&mut window, Grant::SignIn, false);
    assert!(
        window
            .usage
            .consent
            .error
            .as_deref()
            .unwrap()
            .contains("may resume after restart")
    );
    configure(&mut window.usage, preferences);
    apply_intent(
        &mut window.usage,
        UsageEnableIntent {
            sign_in: true,
            client: false,
        },
        before,
    );
    window.usage.oauth.begin_pass_shown(
        &egui::Context::default(),
        std::time::Instant::now(),
        [true, true],
    );
    window.usage.oauth.codex.wait_for_reply();
    assert_eq!(count.load(Ordering::Relaxed), 0);
    let after = versions(&window.usage);
    apply_intent(
        &mut window.usage,
        UsageEnableIntent {
            sign_in: true,
            client: false,
        },
        after,
    );
    window.usage.oauth.begin_pass_shown(
        &egui::Context::default(),
        std::time::Instant::now(),
        [true, true],
    );
    window.usage.oauth.codex.wait_for_reply();
    assert_eq!(count.load(Ordering::Relaxed), 1);
}
#[test]
fn hidden_provider_demand_pauses_new_reads_but_explicit_demand_resumes() {
    let mut view = View::default();
    let count = stub(&mut view);
    configure(
        &mut view,
        Usage {
            codex_sign_in: true,
            ..Default::default()
        },
    );
    let now = std::time::Instant::now();
    let ctx = egui::Context::default();
    view.oauth.begin_pass_shown(&ctx, now, [false, false]);
    view.oauth.codex.wait_for_reply();
    assert_eq!(count.load(Ordering::Relaxed), 0);
    view.oauth.begin_pass_shown(&ctx, now, [false, true]);
    view.oauth.codex.wait_for_reply();
    assert_eq!(count.load(Ordering::Relaxed), 1);
}

#[test]
fn compact_application_frames_keep_configured_source_cadence() {
    use crate::tests::{area_of, one_frame_in, window_of_tabs};
    use std::time::{Duration, Instant};
    for width in [1200.0, 400.0] {
        let mut window = window_of_tabs([["sleep 30", "sleep 30"]]);
        window.chrome.enable();
        window.headers = window.headers.integrated(true);
        let ctx = egui::Context::default();
        crate::fonts::install_bundled(&ctx);
        let count = stub(&mut window.usage);
        let area = area_of(width);
        one_frame_in(&mut window, &ctx, area, vec![]);
        configure(
            &mut window.usage,
            Usage {
                codex_sign_in: true,
                ..Default::default()
            },
        );
        one_frame_in(&mut window, &ctx, area, vec![]);
        window.usage.oauth.codex.wait_for_reply();
        assert_eq!(count.load(Ordering::Relaxed), 1, "width {width}");
        assert_eq!(crate::chrome::strip(&window, area).compact(), width < 600.0);
        window
            .usage
            .oauth
            .codex
            .set_finished_for_test(Instant::now() - Duration::from_secs(600));
        one_frame_in(&mut window, &ctx, area, vec![]);
        window.usage.oauth.codex.wait_for_reply();
        assert_eq!(
            count.load(Ordering::Relaxed),
            2,
            "next read at width {width}"
        );
    }
}
