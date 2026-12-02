//! Explicit launch of the installed Gentle client in a separate console.
use crate::{OpeningLayout, Tab, Window, opening};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::process::Command;

mod setup;

// These fixtures exercise Linux interpreter discovery and real PTY/pipe receivers.
#[cfg(all(test, target_os = "linux"))]
pub(super) mod node_tests;

#[cfg(test)]
mod launch_tests;

pub(super) fn command(program: &Path) -> term_core::Result<Command> {
    #[cfg(target_os = "linux")]
    if env_node_script(program) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|home| home.is_absolute());
        let volta = std::env::var_os("VOLTA_HOME")
            .map(PathBuf::from)
            .filter(|root| root.is_absolute())
            .or_else(|| home.as_ref().map(|home| home.join(".volta")));
        let directories = std::env::split_paths(&path)
            .chain(home.map(|home| home.join(".local/bin")))
            .chain(volta.map(|root| root.join("bin")));
        let node = directories
            .filter(|directory| directory.is_absolute())
            .map(|directory| directory.join("node"))
            .find(|candidate| executable(candidate))
            .ok_or("Gentle Shell requires Node, but no executable Node was found in an absolute PATH directory or its supported user installation locations.")?;
        // D131: dispatchers such as Volta need the original `node` invocation name.
        let mut command = Command::new(node);
        command.arg(program);
        return Ok(command);
    }
    Ok(Command::new(program))
}

#[cfg(target_os = "linux")]
fn env_node_script(program: &Path) -> bool {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    const SHEBANG: &[u8] = b"#!/usr/bin/env node\n";
    // D131 limits interpretation to this script form; special files must not block launch.
    let Ok(mut file) = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(program)
    else {
        return false;
    };
    if !file.metadata().is_ok_and(|metadata| metadata.is_file()) {
        return false;
    }
    let mut header = [0; SHEBANG.len()];
    file.read_exact(&mut header).is_ok() && header == SHEBANG
}

pub(super) fn resolve() -> term_core::Result<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    #[cfg(not(windows))]
    let roots = std::env::var_os("HOME")
        .map(PathBuf::from)
        .into_iter()
        .filter(|home| home.is_absolute())
        .flat_map(|home| {
            let bundle = home.join(".gentle-shell/bin");
            // D131: the Linux desktop can omit a supported user npm installation.
            #[cfg(target_os = "linux")]
            {
                vec![bundle, home.join(".local/bin")]
            }
            #[cfg(not(target_os = "linux"))]
            {
                vec![bundle]
            }
        })
        .collect::<Vec<_>>();
    #[cfg(windows)]
    let roots = [
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("gentle-shell/bin")),
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .map(|p| p.join(".gentle-shell-bundle/bin")),
    ]
    .into_iter()
    .flatten()
    .filter(|path| path.is_absolute())
    .collect::<Vec<_>>();
    discover(std::env::split_paths(&path).chain(roots))
}

fn discover(directories: impl IntoIterator<Item = PathBuf>) -> term_core::Result<PathBuf> {
    for directory in directories.into_iter().filter(|p| p.is_absolute()) {
        #[cfg(windows)]
        let names = ["gentle-shell.exe", "gentle-shell.cmd"];
        #[cfg(not(windows))]
        let names = ["gentle-shell"];
        for name in names {
            let candidate = directory.join(name);
            if executable(&candidate) {
                #[cfg(windows)]
                if name.ends_with(".cmd") {
                    return Err("This Gentle Shell installation uses a Windows .cmd launcher, which Ivy cannot start safely. Run it in a normal console instead.".into());
                }
                return Ok(candidate);
            }
        }
    }
    Err("Gentle Shell was not found in an absolute PATH directory or its bundled installation. Install Gentle Shell and try again.".into())
}

fn executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub(super) fn open(window: &mut Window, ctx: &egui::Context) {
    if !window.gentle_enabled {
        return;
    }
    let started = std::time::Instant::now();
    let focus = window.active().focus;
    let directory = crate::viewer::console_directory(window, focus);
    let name = window.next_pane_name;
    let tab_name = window.next_name;
    window.next_pane_name += 1;
    window.next_name += 1;
    let reads = window.control.read_activity();
    let result = adapter_entry().and_then(|entry| {
        resolve().and_then(|program| {
            launch_client(
                ctx,
                &program,
                directory.as_deref(),
                name,
                reads.clone(),
                Some(&entry),
            )
        })
    });
    let pane = result
        .unwrap_or_else(|error| opening::failed_pane(ctx, name, reads, "gentle-shell", error));
    let layout = OpeningLayout {
        columns: 1,
        rows: 1,
    };
    window.bring_to_front(Ok(Tab::with_panes(vec![pane], &layout, tab_name)), ctx);
    window.timed_separately += started.elapsed();
}

fn adapter_entry() -> term_core::Result<PathBuf> {
    let config = crate::settings::path()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .ok_or("The configuration directory is unavailable")?;
    let entry = setup::install(&config)?;
    if !entry.is_absolute() {
        return Err("The installed Gentle adapter path is not absolute".into());
    }
    Ok(entry)
}

#[cfg(test)]
fn launch(
    ctx: &egui::Context,
    program: &std::path::Path,
    directory: Option<&std::path::Path>,
    name: usize,
    reads: crate::control::ReadActivity,
) -> term_core::Result<crate::Pane> {
    launch_client(ctx, program, directory, name, reads, None)
}

fn launch_client(
    ctx: &egui::Context,
    program: &std::path::Path,
    directory: Option<&std::path::Path>,
    name: usize,
    reads: crate::control::ReadActivity,
    entry: Option<&Path>,
) -> term_core::Result<crate::Pane> {
    let mut command = command(program)?;
    if let Some(entry) = entry {
        if !entry.is_absolute() {
            return Err("The installed Gentle adapter path is not absolute".into());
        }
        command.arg("-e").arg(entry);
    }
    let program = command
        .get_program()
        .to_str()
        .ok_or("Gentle Shell's executable path is not valid text")?;
    let args = command
        .get_args()
        .map(|arg| {
            arg.to_str()
                .map(str::to_owned)
                .ok_or("Gentle Shell's executable path is not valid text")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let directory = directory
        .filter(|path| path.is_dir())
        .ok_or("The active console's working directory is unavailable")?;
    let launch = opening::Launch {
        program,
        args: &args,
        directory: Some(directory),
        path: None,
    };
    if entry.is_some() {
        opening::launch_gentle(ctx, launch, name, reads, true)
    } else {
        opening::launch_exact(
            ctx,
            launch,
            crate::panel_or_none(panel_contract::PanelDir::create()),
            name,
            reads,
        )
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    // The extra user installation candidate is a Linux desktop compatibility choice.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_discovery_includes_user_install_after_existing_candidates() {
        const EXPECTED: &str = "IVY_GENTLE_DISCOVERY_EXPECTED";
        const TEST: &str = "chrome::gentle::tests::linux_discovery_includes_user_install_after_existing_candidates";
        if let Some(expected) = std::env::var_os(EXPECTED) {
            let result = resolve();
            if expected.is_empty() {
                assert!(result.is_err());
            } else {
                assert_eq!(result.unwrap(), PathBuf::from(expected));
            }
            return;
        }

        let root = std::env::temp_dir().join(format!(
            "ivy-gentle-roots-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let home = root.join("home with spaces");
        let user = home.join(".local/bin/gentle-shell");
        let bundle = home.join(".gentle-shell/bin/gentle-shell");
        let path_client = root.join("desktop bin/gentle-shell");
        let install = |program: &Path| {
            std::fs::create_dir_all(program.parent().unwrap()).unwrap();
            std::fs::write(program, "#!/bin/sh\nexit 0\n").unwrap();
            std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o700)).unwrap();
        };
        let check = |home: Option<&Path>, path: &std::ffi::OsStr, expected: Option<&Path>| {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child.args(["--exact", TEST, "--nocapture"]);
            child.env("PATH", path).env_remove("HOME");
            if let Some(home) = home {
                child.env("HOME", home);
            }
            child.env(EXPECTED, expected.map(Path::as_os_str).unwrap_or_default());
            let output = child.output().unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        };
        let untrusted = std::env::join_paths(["", ".", "relative"]).unwrap();
        install(&user);
        check(Some(&home), &untrusted, Some(&user));
        install(&bundle);
        check(Some(&home), &untrusted, Some(&bundle));
        install(&path_client);
        let desktop = std::env::join_paths([path_client.parent().unwrap()]).unwrap();
        check(Some(&home), &desktop, Some(&path_client));
        std::fs::set_permissions(&path_client, std::fs::Permissions::from_mode(0o600)).unwrap();
        check(Some(&home), &desktop, Some(&bundle));
        std::fs::remove_file(&bundle).unwrap();
        check(Some(&home), &desktop, Some(&user));
        check(Some(Path::new("relative-home")), &untrusted, None);
        check(None, &untrusted, None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_client_produces_a_visible_failure() {
        let ctx = egui::Context::default();
        let reads = crate::control::ReadActivity::default();
        let missing = "/nonexistent-ivy-gentle-client";
        let error = launch(
            &ctx,
            Path::new(missing),
            Some(std::env::temp_dir().as_path()),
            0,
            reads.clone(),
        )
        .err()
        .unwrap();
        let pane = opening::failed_pane(&ctx, 0, reads, missing, error);
        assert_eq!(
            pane.pty.notice(),
            Some("This console's program could not be started.")
        );
        assert!(
            pane.pty
                .startup_failure
                .as_ref()
                .unwrap()
                .program
                .contains(missing)
        );
        assert!(pane.pty.keeps_open());
    }

    #[test]
    fn client_starts_in_the_given_directory_without_arguments() {
        let root = std::env::temp_dir().join(format!(
            "ivy-gentle-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let directory = root.join("project with spaces;literal");
        std::fs::create_dir(&directory).unwrap();
        let program = root.join("gentle-fixture");
        let output = root.join("observed");
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$PWD\" \"$#\" > '{}'\nexec /bin/cat\n",
                output.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let pane = launch(
            &egui::Context::default(),
            &program,
            Some(&directory),
            0,
            Default::default(),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let expected = format!("{}\n0\n", directory.display());
        while std::fs::read_to_string(&output).ok().as_deref() != Some(&expected)
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(std::fs::read_to_string(&output).unwrap(), expected);
        drop(pane);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn discovery_ignores_empty_and_relative_directories_and_finds_absolute_install() {
        let root = std::env::current_dir().unwrap().join(format!(
            ".ivy-gentle-discover-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let binary = root.join("gentle-shell");
        std::fs::write(&binary, "fixture").unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
        let relative = root.file_name().unwrap().into();
        assert!(discover([PathBuf::new(), PathBuf::from("."), relative]).is_err());
        assert_eq!(
            discover([PathBuf::new(), PathBuf::from("."), root.clone()]).unwrap(),
            binary
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn absolute_executable_is_selected_and_cmd_is_reported() {
        let root = std::env::temp_dir().join(format!(
            "ivy-gentle-discover-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let cmd = root.join("gentle-shell.cmd");
        std::fs::write(&cmd, "fixture").unwrap();
        let error = discover([PathBuf::new(), PathBuf::from("."), root.clone()]).unwrap_err();
        assert!(error.to_string().contains(".cmd"));
        let executable = root.join("gentle-shell.exe");
        std::fs::write(&executable, "fixture").unwrap();
        assert_eq!(
            discover([PathBuf::new(), PathBuf::from("."), root.clone()]).unwrap(),
            executable
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
