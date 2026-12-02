//! Shared pane construction for a launched program and a visible startup failure.
use super::*;

pub(crate) fn launch_gentle(
    ctx: &egui::Context,
    program: Launch<'_>,
    name: usize,
    reads: control::ReadActivity,
    enabled: bool,
) -> term_core::Result<Pane> {
    if !enabled {
        return Err("Gentle integration is disabled".into());
    }
    let panel = PanelDir::create()?;
    let prepared = control::gentle::PreparedLaunch::new(ctx, &panel, reads.clone(), enabled)?;
    launch_configured(
        ctx,
        program,
        Some(panel),
        name,
        reads,
        LaunchOptions {
            fallback: false,
            integration: None,
            gentle: Some(prepared),
            #[cfg(target_os = "linux")]
            quota: None,
        },
    )
}

pub(super) fn assemble_pane(
    ctx: &egui::Context,
    name: usize,
    reads: control::ReadActivity,
    panel: Option<PanelDir>,
    integration: Option<shell_integration::Prepared>,
    pty: crate::launch::Process,
    output: std::sync::mpsc::Receiver<Vec<u8>>,
) -> Pane {
    assemble_prepared(ctx, name, reads, panel, integration, pty, output, None)
}

#[allow(clippy::too_many_arguments)] // The prepared endpoint shares the pane-construction boundary.
fn assemble_prepared(
    ctx: &egui::Context,
    name: usize,
    reads: control::ReadActivity,
    panel: Option<PanelDir>,
    integration: Option<shell_integration::Prepared>,
    mut pty: crate::launch::Process,
    output: std::sync::mpsc::Receiver<Vec<u8>>,
    gentle: Option<control::gentle::PreparedLaunch>,
) -> Pane {
    pty.context = Some(ctx.clone());

    #[cfg(test)]
    crate::tests::completed_operation(crate::tests::OperationWork::Launch);

    let waker = ctx.clone();
    let wake: std::sync::Arc<dyn Fn() + Send + Sync> =
        std::sync::Arc::new(move || waker.request_repaint());
    let output_wake = std::sync::Arc::clone(&wake);
    let pty_output = PtyOutput::new(output, move || output_wake());
    let mut restoration = crate::restoration::PaneState {
        wake: Some(wake),
        ..Default::default()
    };
    let callback = restoration.route.callback();
    // Diagnostic attribution has its own lifetime and is installed regardless of whether session
    // restoration is enabled. The listener starts below, after the PTY root already exists.
    let provenance_inspector = pty
        .foreground_scope()
        .map(panel::provenance_route::inspector)
        .unwrap_or_else(|_| panel::provenance_route::unavailable());
    let prebound = gentle.is_some();
    let (panel_state, control) = if let Some(prepared) = gentle {
        #[allow(unused_mut)]
        let mut state = prepared.state;
        #[cfg(windows)]
        prepared.control.install_windows_document(&mut state);
        (state, Some(prepared.control))
    } else if pty.pending() || pty.failure.is_some() {
        (panel::PanelState::default(), None)
    } else {
        panel::pane::state_and_control_with_authority(
            ctx,
            panel.as_ref(),
            reads,
            Some(callback),
            pty.foreground_scope()
                .ok()
                .map(crate::panel::overlay::Authority::new),
            provenance_inspector,
        )
    };

    let mut pane = Pane {
        signals: Default::default(),
        name,
        label: None,
        project: None,
        program: None,
        restoration,
        pty,
        pty_output,
        _shell_integration: integration,
        image: Default::default(),
        panel,
        control,
        panel_state,
        to_reread: Flag::raised(),
        screen: Screen::new(INITIAL_GRID),
        painted_console: None,
        received: Vec::new(),
        keystrokes: Vec::new(),
        held: None,
        typed: false,
        search: crate::search::OnThisConsole::default(),
        measured: INITIAL_GRID,
        timings: Timings::default(),
        pending_measurement: None,
        panel_reread_unpainted: std::time::Duration::ZERO,
        control_unpainted: std::time::Duration::ZERO,
        reflowed: std::time::Duration::ZERO,
        pending_wheel: WheelInput::default(),
        panel_width: panel::DEFAULT_WIDTH,
        folded: false,
        taken_over: None,
    };
    if prebound {
        control::gentle::arm_gentle_pane(&mut pane);
    }
    pane
}

pub(super) struct LaunchOptions {
    pub(super) fallback: bool,
    pub(super) integration: Option<shell_integration::Prepared>,
    pub(super) gentle: Option<control::gentle::PreparedLaunch>,
    #[cfg(target_os = "linux")]
    pub(super) quota: Option<crate::usage::QuotaStartup>,
}

pub(super) fn launch_configured(
    ctx: &egui::Context,
    program: Launch<'_>,
    panel: Option<PanelDir>,
    name: usize,
    reads: control::ReadActivity,
    options: LaunchOptions,
) -> term_core::Result<Pane> {
    let LaunchOptions {
        fallback,
        integration,
        gentle,
        #[cfg(target_os = "linux")]
        quota,
    } = options;
    let Launch {
        program,
        args,
        directory,
        path,
    } = program;
    let args = integration
        .as_ref()
        .map_or(args, |prepared| prepared.args());
    let mut identity = crate::panel::pane::launch_identity(panel.as_ref());
    let helper = crate::resume::helper_path();
    if gentle.is_some() && helper.is_none() {
        return Err("Ivy's session helper is unavailable for Gentle".into());
    }
    // A nested Ivy process must never pass its own launch grant to an ordinary console.
    identity.push((
        "IVY_GENTLE_ATTACH_TOKEN",
        gentle
            .as_ref()
            .map(|prepared| std::ffi::OsStr::new(&prepared.token)),
    ));
    identity.push((
        "IVY_SESSION_HELPER",
        helper.as_deref().map(std::path::Path::as_os_str),
    ));
    if let Some(path) = path {
        identity.push(("PATH", Some(path)));
    }
    if let Some(prepared) = &integration {
        identity.extend(prepared.env());
    }
    #[cfg(target_os = "linux")]
    let quota_endpoint = quota.as_ref().map(|startup| startup.endpoint().to_owned());
    #[cfg(target_os = "linux")]
    if let Some(endpoint) = &quota_endpoint {
        identity.push((
            panel_control::quota::ENDPOINT_ENV,
            Some(endpoint.as_os_str()),
        ));
    }
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    let launch_waker = ctx.clone();
    let (pty, output) = crate::launch::Process::start_configured(
        std::sync::Arc::new(move || launch_waker.request_repaint()),
        reads.clone(),
        crate::launch::Request {
            program,
            args: &borrowed,
            size: INITIAL_GRID,
            env: &identity,
            directory,
            fallback,
        },
        #[cfg(target_os = "linux")]
        quota,
    )?;

    Ok(assemble_prepared(
        ctx,
        name,
        reads,
        panel,
        integration,
        pty,
        output,
        gentle,
    ))
}
