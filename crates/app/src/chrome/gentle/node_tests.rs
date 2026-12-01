use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::time::{Duration, Instant};

const ROOT: &str = "IVY_NODE_TEST_ROOT";
const CASE: &str = "IVY_NODE_TEST_CASE";

pub(in crate::chrome) fn isolated(test: &str, receive: impl Fn(&Path, &str)) {
    if let Some(root) = std::env::var_os(ROOT) {
        receive(Path::new(&root), &std::env::var(CASE).unwrap());
        return;
    }
    for case in [
        "path",
        "local",
        "volta",
        "home-volta",
        "relative-volta",
        "explicit-volta-missing",
        "missing",
        "unknown",
    ] {
        let mut unique = [0; 8];
        getrandom::fill(&mut unique).unwrap();
        let root =
            std::env::temp_dir().join(format!("ivy-node-319-{:x}", u64::from_ne_bytes(unique)));
        let home = root.join("home with spaces;literal");
        for dir in [
            "desktop bin;literal",
            "explicit-volta/bin",
            "project with spaces;literal",
        ] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for dir in [".local/bin", ".volta/bin"] {
            std::fs::create_dir_all(home.join(dir)).unwrap();
        }
        symlink("/bin/sh", root.join("desktop bin;literal/sh")).unwrap();
        let script = root.join("desktop bin;literal/gentle-shell");
        install(
            &script,
            &format!(
                "{}\n{}",
                if case == "unknown" {
                    "#!/bin/sh"
                } else {
                    "#!/usr/bin/env node"
                },
                r#"printf '%s\n' "$PWD" "$PATH" "$#" "$@" > "$IVY_SCRIPT_OBSERVED"
if [ "$#" -eq 0 ]; then exit 0; fi
while IFS= read -r line; do
 case "$line" in
  *'"id":"ivy-initial-task"'*)
   printf '%s\n' "$line" > "$IVY_PROMPT_OBSERVED"
   printf '%s\n' '{"type":"response","id":"ivy-initial-task","command":"prompt","success":true,"data":{"disposition":"handled"}}'
   ;;
 esac
done
"#
            ),
        );
        let shim = root.join("dispatcher");
        install(
            &shim,
            "#!/bin/sh\nprintf '%s\\n' \"$0\" \"$PWD\" \"$PATH\" \"$#\" \"$@\" > \"$IVY_NODE_OBSERVED\"\nexec /bin/sh \"$@\"\n",
        );
        for relative in ["node", "relative/node", "relative-volta/bin/node"] {
            let decoy = root.join("project with spaces;literal").join(relative);
            std::fs::create_dir_all(decoy.parent().unwrap()).unwrap();
            symlink(&shim, decoy).unwrap();
        }
        let candidates = [
            root.join("desktop bin;literal/node"),
            home.join(".local/bin/node"),
            root.join("explicit-volta/bin/node"),
            home.join(".volta/bin/node"),
        ];
        let selected = match case {
            "path" => Some(0),
            "local" => Some(1),
            "volta" => Some(2),
            "home-volta" | "relative-volta" => Some(3),
            _ => None,
        };
        for (index, candidate) in candidates.iter().enumerate() {
            if selected.is_some_and(|first| index >= first)
                || case == "explicit-volta-missing" && index == 3
            {
                symlink(&shim, candidate).unwrap();
            }
        }
        let path = std::env::join_paths([
            Path::new(""),
            Path::new("relative"),
            root.join("desktop bin;literal").as_path(),
        ])
        .unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", test, "--nocapture"])
            .current_dir(root.join("project with spaces;literal"))
            .env(ROOT, &root)
            .env(CASE, case)
            .env("HOME", &home)
            .env("PATH", path)
            .env("IVY_NODE_OBSERVED", root.join("node-observed"))
            .env("IVY_SCRIPT_OBSERVED", root.join("script-observed"))
            .env("IVY_PROMPT_OBSERVED", root.join("prompt-observed"))
            .env_remove("VOLTA_HOME");
        if case == "relative-volta" {
            command.env("VOLTA_HOME", "relative-volta");
        } else if case != "home-volta" {
            command.env("VOLTA_HOME", root.join("explicit-volta"));
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{case}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn disabled_integration_does_not_launch_a_discovered_node_script() {
    isolated(
        "chrome::gentle::node_tests::disabled_integration_does_not_launch_a_discovered_node_script",
        |root, _case| {
            let mut window = crate::tests::window_of_tabs([["exec /bin/cat", "exec /bin/cat"]]);
            let ctx = egui::Context::default();
            window.gentle_enabled = false;
            let names = (window.next_name, window.next_pane_name);
            open(&mut window, &ctx);
            assert_eq!((window.next_name, window.next_pane_name), names);
            assert!(!root.join("node-observed").exists());
            assert!(!root.join("script-observed").exists());
        },
    );
}

fn install(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
}

pub(in crate::chrome) fn missing(case: &str) -> bool {
    matches!(case, "missing" | "explicit-volta-missing")
}

pub(in crate::chrome) fn verify(root: &Path, case: &str, rpc: bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let marker = root.join(if rpc {
        "prompt-observed"
    } else {
        "script-observed"
    });
    while !marker.exists() {
        assert!(
            Instant::now() < deadline,
            "the selected script never received the launch"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let cwd = root.join("project with spaces;literal");
    let path = std::env::var("PATH").unwrap();
    let args = if rpc { "2\n--mode\nrpc\n" } else { "0\n" };
    let expected = format!("{}\n{path}\n{args}", cwd.display());
    while std::fs::read_to_string(root.join("script-observed"))
        .ok()
        .as_deref()
        != Some(&expected)
    {
        assert!(
            Instant::now() < deadline,
            "the selected script's receipt was incomplete"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    if case == "unknown" {
        assert!(!root.join("node-observed").exists());
        return;
    }
    let home = root.join("home with spaces;literal");
    let node = match case {
        "path" => root.join("desktop bin;literal/node"),
        "local" => home.join(".local/bin/node"),
        "volta" => root.join("explicit-volta/bin/node"),
        _ => home.join(".volta/bin/node"),
    };
    let fixed = if rpc { "3" } else { "1" };
    let tail = if rpc { "--mode\nrpc\n" } else { "" };
    assert_eq!(
        std::fs::read_to_string(root.join("node-observed")).unwrap(),
        format!(
            "{}\n{}\n{path}\n{fixed}\n{}\n{tail}",
            node.display(),
            cwd.display(),
            root.join("desktop bin;literal/gentle-shell").display()
        )
    );
    if rpc {
        let prompt: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(marker).unwrap()).unwrap();
        assert_eq!(prompt["message"], "literal task ; $(do not execute)");
    }
}

#[test]
fn ordinary_env_node_launch_reaches_the_selected_script() {
    isolated(
        "chrome::gentle::node_tests::ordinary_env_node_launch_reaches_the_selected_script",
        |root, case| {
            let result = launch(
                &egui::Context::default(),
                &resolve().unwrap(),
                Some(&root.join("project with spaces;literal")),
                0,
                Default::default(),
            );
            if missing(case) {
                assert!(result.err().unwrap().to_string().contains("requires Node"));
                assert!(!root.join("node-observed").exists());
                return;
            }
            let pane = result.unwrap();
            verify(root, case, false);
            drop(pane);
        },
    );
}

#[test]
fn unknown_and_special_files_keep_direct_invocation() {
    let root = std::env::temp_dir().join(format!("ivy-node-319-header-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("script");
    for contents in [
        b"#!/usr/bin/env node --flag\n".as_slice(),
        b"#!/usr/bin/env node",
        b"\x7fELF",
        b"#!/bin/sh\n",
    ] {
        install(&path, std::str::from_utf8(contents).unwrap());
        let command = command(&path).unwrap();
        assert_eq!(command.get_program(), path);
        assert_eq!(command.get_args().count(), 0);
    }
    std::fs::remove_file(&path).unwrap();
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let name = CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: name is NUL terminated and remains alive for this filesystem operation.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o700) }, 0);
    assert_eq!(command(&path).unwrap().get_program(), path);
    std::fs::remove_dir_all(root).unwrap();
}
