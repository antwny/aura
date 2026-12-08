//! Relaunch the installed binary after the old process has released its D-Bus name.
use std::io::Read;
use std::path::Path;
use std::process::{ChildStdin, Command, Stdio};

pub fn schedule(target: &Path, hidden: bool) -> Result<ChildStdin, String> {
    if !target.is_file() {
        return Err(format!(
            "Updated executable is missing: {}",
            target.display()
        ));
    }
    let mut child = match Command::new(target)
        .arg("--restart-helper")
        .arg(if hidden { "hidden" } else { "visible" })
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            rollback_if_appimage(target)?;
            return Err(format!("Could not start updated Aura: {error}"));
        }
    };
    std::thread::sleep(std::time::Duration::from_millis(50));
    match child.try_wait() {
        Ok(Some(status)) => {
            rollback_if_appimage(target)?;
            return Err(format!(
                "Updated Aura exited before restart handoff: {status}"
            ))
        }
        Err(error) => {
            rollback_if_appimage(target)?;
            return Err(format!("Could not verify updated Aura process: {error}"));
        }
        Ok(None) => {}
    }
    child
        .stdin
        .take()
        .ok_or_else(|| "Could not establish restart handoff.".to_string())
}

pub fn run_helper() {
    // The only writer is the old GUI process. EOF means it has exited and
    // released its Wayland and D-Bus connections, regardless of desktop speed.
    let mut input = std::io::stdin();
    let mut byte = [0u8; 1];
    while let Ok(1) = input.read(&mut byte) {}
    wait_for_old_instance();
    let executable = if crate::appimage::is_appdir_active() {
        crate::appimage::image_file()
    } else {
        std::env::current_exe().ok()
    };
    let Some(executable) = executable else {
        eprintln!("[Aura] Cannot locate a persistent executable for restart.");
        return;
    };
    let hidden = std::env::args().nth(2).as_deref() == Some("hidden");
    let launch_arg = if hidden { "--restart-session-hidden" } else { "--restart-session" };
    for attempt in 0..5 {
        match Command::new(&executable)
            .arg(launch_arg)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                // A short-lived child may have delegated to the old D-Bus
                // owner during the handoff. Retry until a new instance stays up.
                std::thread::sleep(std::time::Duration::from_millis(400));
                if matches!(child.try_wait(), Ok(None)) {
                    if crate::appimage::is_running_integrated_image() {
                        if let Err(error) =
                            crate::online::updater::discard_appimage_rollback(&executable)
                        {
                            eprintln!("[Aura] {error}");
                        }
                    }
                    return;
                }
            }
            Err(error) => eprintln!("[Aura] Could not relaunch after update: {error}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(300 * (attempt + 1)));
    }
    if crate::appimage::is_running_integrated_image() {
        match crate::online::updater::restore_appimage_rollback(&executable) {
            Ok(true) => {
                eprintln!("[Aura] New AppImage failed to stay running; restored the previous image.");
                if let Err(error) = Command::new(&executable)
                    .arg(launch_arg)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .spawn()
                {
                    eprintln!("[Aura] Could not launch the restored AppImage: {error}");
                }
                return;
            }
            Ok(false) => {}
            Err(error) => eprintln!("[Aura] {error}"),
        }
    }
    eprintln!("[Aura] Updated Aura could not stay running after restart.");
}

fn rollback_if_appimage(target: &Path) -> Result<(), String> {
    if !crate::appimage::is_running_integrated_image() {
        return Ok(());
    }
    match crate::online::updater::restore_appimage_rollback(target)? {
        true => {
            eprintln!("[Aura] Updated AppImage could not start; the previous image was restored.");
            Ok(())
        }
        false => Ok(()),
    }
}

fn wait_for_old_instance() {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        std::thread::sleep(std::time::Duration::from_secs(1));
        return;
    };
    runtime.block_on(async {
        let Ok(connection) = zbus::Connection::session().await else {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            return;
        };
        let Ok(proxy) = zbus::fdo::DBusProxy::new(&connection).await else {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            return;
        };
        let name = zbus::names::BusName::try_from("io.github.antwny.aura")
            .expect("Aura's D-Bus name is valid");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while std::time::Instant::now() < deadline {
            if matches!(proxy.name_has_owner(name.clone()).await, Ok(false)) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    #[test]
    fn helper_handoff_waits_for_parent_and_handles_spaced_paths() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("updated aura");
        let marker = dir.path().join("started");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nread line || true\nprintf started > '{}'\n",
                marker.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let guard = schedule(&script, false).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(!marker.exists());
        drop(guard);
        let deadline = Instant::now() + Duration::from_secs(3);
        while !marker.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(marker.exists());
    }

    #[test]
    fn missing_target_does_not_close_current_app() {
        let dir = tempfile::tempdir().unwrap();
        assert!(schedule(&dir.path().join("missing aura"), false).is_err());
    }
}
