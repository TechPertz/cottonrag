//! Starting the daemon, now or at login, under systemd when it is there.
use std::path::PathBuf;
use std::process::{Command, Stdio};

const UNIT: &str = "cottonrag.service";

fn units() -> PathBuf {
    crate::dir("XDG_CONFIG_HOME", ".config").join("systemd/user")
}

/// Whether Cottonrag starts at login.
pub fn enabled() -> bool {
    units().join("graphical-session.target.wants").join(UNIT).symlink_metadata().is_ok()
}

fn exe() -> Result<String, String> {
    let p = std::env::current_exe().map_err(|e| e.to_string())?;
    // Linux marks a binary replaced by an update; the new one is at the same path.
    Ok(p.to_string_lossy().trim_end_matches(" (deleted)").to_string())
}

fn ok(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn systemctl(args: &[&str]) -> Result<(), String> {
    if ok("systemctl", &[&["--user"], args].concat()) { Ok(()) } else { Err(format!("systemctl --user {} failed", args.join(" "))) }
}

pub fn autostart(on: bool) -> Result<(), String> {
    if !on {
        return if enabled() { systemctl(&["disable", UNIT]) } else { Ok(()) };
    }
    let unit = include_str!("../contrib/cottonrag.service").replace("%h/.local/bin/cottonrag", &exe()?);
    crate::write_atomic(&units().join(UNIT), &unit)?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", UNIT])?;
    // Hand over to the new unit if we were already running some other way.
    if !ok("systemctl", &["--user", "is-active", UNIT]) && crate::daemon::send(&["quit".into()]).is_some() {
        systemctl(&["start", UNIT])?;
    }
    Ok(())
}

/// Starts the daemon in its own unit, so it outlives whatever asked for it (a
/// terminal, the bar) and the screen is put back even after a crash.
pub fn spawn() -> Result<(), String> {
    if enabled() && systemctl(&["start", UNIT]).is_ok() {
        return Ok(());
    }
    let exe = exe()?;
    let post = format!("ExecStopPost={exe} restore --after-exit");
    let mut args = vec!["--user".to_string(), "--quiet".into(), "--collect".into(), "--unit=cottonrag-session".into(), "-p".into(), post];
    for v in ["HYPRLAND_INSTANCE_SIGNATURE", "XDG_CONFIG_HOME", "XDG_STATE_HOME", "PATH"] {
        if let Ok(x) = std::env::var(v) {
            args.push(format!("--setenv={v}={x}"));
        }
    }
    args.extend([exe.clone(), "daemon".into()]);
    if ok("systemd-run", &args.iter().map(String::as_str).collect::<Vec<_>>()) {
        return Ok(());
    }
    use std::os::unix::process::CommandExt;
    Command::new(exe)
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}
