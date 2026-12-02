//! A running TUI can reload while another launch installs assets; never replace its siblings.
use sha2::{Digest, Sha256};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const ASSETS: [(&str, &str); 4] = [
    (
        "ivy-gentle.ts",
        include_str!("../../../../../resources/agent-integrations/gentle/ivy-gentle.ts"),
    ),
    (
        "owner.ts",
        include_str!("../../../../../resources/agent-integrations/gentle/owner.ts"),
    ),
    (
        "projection.ts",
        include_str!("../../../../../resources/agent-integrations/gentle/projection.ts"),
    ),
    (
        "transport.ts",
        include_str!("../../../../../resources/agent-integrations/gentle/transport.ts"),
    ),
];
static SERIAL: AtomicU64 = AtomicU64::new(0);

pub(super) fn install(config: &Path) -> io::Result<PathBuf> {
    install_bundle(config, &ASSETS, |_, _| {})
}

fn install_bundle(
    config: &Path,
    assets: &[(&str, &str)],
    mut written: impl FnMut(usize, &Path),
) -> io::Result<PathBuf> {
    if !config.is_absolute() {
        return Err(io::Error::other(
            "Ivy's configuration directory is not absolute",
        ));
    }
    fs::create_dir_all(config)?;
    directory(config)?;
    let integrations = child_directory(config, "agent-integrations")?;
    let store = child_directory(&integrations, "gentle")?;
    let destination = store.join(revision(assets));
    match fs::symlink_metadata(&destination) {
        Ok(_) => {
            verify_bundle(&destination, assets)?;
            return Ok(destination.join("ivy-gentle.ts"));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let temporary = store.join(format!(
        ".staging-{}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    create_directory(&temporary)?;
    let result = (|| {
        for (index, (name, content)) in assets.iter().enumerate() {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(temporary.join(name))?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
            written(index, &temporary);
        }
        verify_bundle(&temporary, assets)?;
        if let Err(error) = fs::rename(&temporary, &destination) {
            // A concurrent installer may publish the same complete revision first.
            if verify_bundle(&destination, assets).is_err() {
                return Err(error);
            }
        }
        verify_bundle(&destination, assets)?;
        Ok(destination.join("ivy-gentle.ts"))
    })();
    // This directory was created above for this attempt; published revisions are never swept.
    match fs::remove_dir_all(&temporary) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) if result.is_ok() => return Err(error),
        Err(_) => {}
    }
    result
}

fn revision(assets: &[(&str, &str)]) -> String {
    let mut hash = Sha256::new();
    for (name, content) in assets {
        for value in [name.as_bytes(), content.as_bytes()] {
            hash.update((value.len() as u64).to_le_bytes());
            hash.update(value);
        }
    }
    format!("{:x}", hash.finalize())
}

fn redirected(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_type().is_symlink() || metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn owned(metadata: &fs::Metadata) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // Executable assets must not be writable by another local account or group.
        if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o022 != 0 {
            return Err(io::Error::other(
                "Gentle adapter destination is not privately writable",
            ));
        }
    }
    if redirected(metadata) {
        return Err(io::Error::other("Gentle adapter destination is redirected"));
    }
    Ok(())
}

fn directory(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    owned(&metadata)?;
    if !metadata.is_dir() {
        return Err(io::Error::other(
            "Gentle adapter destination is not a directory",
        ));
    }
    Ok(())
}

fn create_directory(path: &Path) -> io::Result<()> {
    let builder = DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = builder;
        builder.mode(0o700);
        builder
    };
    builder.create(path)
}

fn child_directory(parent: &Path, name: &str) -> io::Result<PathBuf> {
    let path = parent.join(name);
    match create_directory(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    directory(&path)?;
    Ok(path)
}

fn verify_bundle(path: &Path, assets: &[(&str, &str)]) -> io::Result<()> {
    directory(path)?;
    if fs::read_dir(path)?.count() != assets.len() {
        return Err(io::Error::other(
            "Gentle adapter revision has unexpected entries",
        ));
    }
    for (name, content) in assets {
        let file_path = path.join(name);
        let metadata = fs::symlink_metadata(&file_path)?;
        owned(&metadata)?;
        if !metadata.is_file() || metadata.len() != content.len() as u64 {
            return Err(io::Error::other(
                "Gentle adapter revision is incomplete or modified",
            ));
        }
        let mut file = File::open(file_path)?;
        let mut bytes = Vec::with_capacity(content.len() + 1);
        Read::by_ref(&mut file)
            .take(content.len() as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes != content.as_bytes() {
            return Err(io::Error::other(
                "Gentle adapter revision differs from this Ivy build",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ivy-gentle-assets-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        create_directory(&path).unwrap();
        path
    }
    const OLD: [(&str, &str); 4] = [
        ("ivy-gentle.ts", "old-entry"),
        ("owner.ts", "old-owner"),
        ("projection.ts", "old-projection"),
        ("transport.ts", "old-transport"),
    ];
    const NEW: [(&str, &str); 4] = [
        ("ivy-gentle.ts", "new-entry"),
        ("owner.ts", "new-owner"),
        ("projection.ts", "new-projection"),
        ("transport.ts", "new-transport"),
    ];
    fn contents(entry: &Path) -> Vec<String> {
        OLD.iter()
            .map(|(name, _)| fs::read_to_string(entry.parent().unwrap().join(name)).unwrap())
            .collect()
    }
    #[test]
    fn a_partial_new_install_cannot_mix_a_live_sessions_siblings() {
        let root = root();
        fs::write(root.join("settings.json"), "user-settings").unwrap();
        let old = install_bundle(&root, &OLD, |_, _| {}).unwrap();
        let expected = OLD
            .iter()
            .map(|(_, text)| text.to_string())
            .collect::<Vec<_>>();
        let mut during = None;
        let new = install_bundle(&root, &NEW, |index, _| {
            if index == 1 {
                during = Some(contents(&old));
            }
        })
        .unwrap();
        assert_eq!(during.unwrap(), expected);
        assert_eq!(contents(&old), expected);
        assert_eq!(
            contents(&new),
            NEW.iter()
                .map(|(_, text)| text.to_string())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            fs::read_to_string(root.join("settings.json")).unwrap(),
            "user-settings"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn published_corruption_is_refused_without_repairing_in_place() {
        let root = root();
        let path = install_bundle(&root, &OLD, |_, _| {}).unwrap();
        assert_eq!(install_bundle(&root, &OLD, |_, _| {}).unwrap(), path);
        fs::write(&path, "bad-entry").unwrap();
        assert!(install_bundle(&root, &OLD, |_, _| {}).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "bad-entry");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn concurrent_installers_reuse_one_complete_revision() {
        let root = root();
        let published_together = (std::sync::Mutex::new(0), std::sync::Condvar::new());
        let write_all_before_publish = |index: usize, _: &Path| {
            if index == OLD.len() - 1 {
                let (staged, wake) = &published_together;
                let mut staged = staged.lock().expect("installer staging mutex poisoned");
                *staged += 1;
                wake.notify_all();
                let (staged, _) = wake
                    .wait_timeout_while(staged, std::time::Duration::from_secs(3), |count| {
                        *count < 2
                    })
                    .expect("installer staging mutex poisoned while waiting");
                assert_eq!(
                    *staged, 2,
                    "both installers must finish staging within3s before either publishes"
                );
            }
        };
        let paths = std::thread::scope(|scope| {
            let first =
                scope.spawn(|| install_bundle(&root, &OLD, write_all_before_publish).unwrap());
            let second =
                scope.spawn(|| install_bundle(&root, &OLD, write_all_before_publish).unwrap());
            [first.join().unwrap(), second.join().unwrap()]
        });
        assert_eq!(paths[0], paths[1]);
        assert_eq!(
            contents(&paths[0]),
            OLD.iter()
                .map(|(_, text)| text.to_string())
                .collect::<Vec<_>>()
        );
        fs::remove_dir_all(root).unwrap();
    }
    crate::windows_unix_omission!(
        redirected_owned_directory_is_refused,
        "unix-only: plants a real symlink in the owned adapter path"
    );
    #[cfg(unix)]
    #[test]
    fn redirected_owned_directory_is_refused() {
        let root = root();
        let outside = root.join("outside");
        create_directory(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("agent-integrations")).unwrap();
        assert!(install_bundle(&root, &OLD, |_, _| {}).is_err());
        assert!(fs::read_dir(outside).unwrap().next().is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
