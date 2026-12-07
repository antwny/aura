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
    let mut child = Command::new(target)
        .arg("--restart-helper")
        .arg(if hidden { "hidden" } else { "visible" })
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("Could not start updated Aura: {e}"))?;
    std::thread::sleep(std::time::Duration::from_millis(50));
    match child.try_wait() {
        Ok(Some(status)) => {
            return Err(format!(
                "Updated Aura exited before restart handoff: {status}"
            ))
        }
        Err(error) => return Err(format!("Could not verify updated Aura process: {error}")),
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
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        let owner = Command::new("gdbus").args(["call", "--session", "--dest",
            "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus", "--method",
            "org.freedesktop.DBus.NameHasOwner", "io.github.antwny.aura"])
            .output().ok().map(|out| String::from_utf8_lossy(&out.stdout).contains("true"))
            .unwrap_or(false);
        if !owner { break; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let hidden = std::env::args().nth(2).as_deref() == Some("hidden");
    let mut command = Command::new(executable);
    command.arg(if hidden { "--restart-session-hidden" } else { "--restart-session" });
    if let Err(error) = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
    {
        eprintln!("[Aura] Could not relaunch after update: {error}");
    }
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
