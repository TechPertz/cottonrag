//! Holds hardware backlights at full so the picture can be dimmed in software instead.
//! That avoids PWM flicker on screens that dim by switching the backlight on and off.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

/// What to put back: a backlight we changed and the level it had.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub monitor: String,
    pub target: Target,
    pub level: u32,
    pub max: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    /// A laptop panel in /sys/class/backlight.
    Panel(String),
    /// An external monitor on an I2C bus.
    Ddc(u32),
}

/// Where to look for hardware. Tests point this at a fake tree.
fn sys(class: &str) -> std::path::PathBuf {
    let root = std::env::var("COTTONRAG_SYSFS").unwrap_or_else(|_| "/sys".into());
    Path::new(&root).join("class").join(class)
}

fn num(p: impl AsRef<Path>) -> Option<u32> {
    fs::read_to_string(p).ok()?.trim().parse().ok()
}

fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    // `timeout` because a monitor that ignores DDC can stall ddcutil for a long time.
    let o = Command::new("timeout").arg("10").arg(cmd).args(args).output().map_err(|e| format!("{cmd}: {e}"))?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).into());
    }
    Err(format!("{cmd} {} failed: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim()))
}

fn ddc(bus: u32, args: &[&str]) -> Result<String, String> {
    let bus = bus.to_string();
    run("ddcutil", &[&["--bus", &bus, "--skip-ddc-checks"], args].concat())
}

fn set(t: &Target, level: u32) -> Result<(), String> {
    let level = level.to_string();
    match t {
        Target::Panel(d) => run("brightnessctl", &["-q", "-d", d, "set", &level]).map(drop),
        Target::Ddc(bus) => ddc(*bus, &["setvcp", "10", &level]).map(drop),
    }
}

fn internal(monitor: &str) -> bool {
    ["eDP", "LVDS", "DSI"].iter().any(|p| monitor.starts_with(p))
}

fn find(monitor: &str) -> Result<Saved, String> {
    let saved = |target, level, max| Saved { monitor: monitor.into(), target, level, max };
    if internal(monitor) {
        for e in fs::read_dir(sys("backlight")).into_iter().flatten().flatten() {
            if let (Some(l), Some(m)) = (num(e.path().join("brightness")), num(e.path().join("max_brightness"))) {
                return Ok(saved(Target::Panel(e.file_name().to_string_lossy().into()), l, m));
            }
        }
        return Err(format!("{monitor}: no backlight found"));
    }
    for e in fs::read_dir(sys("drm")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.split_once('-').map(|x| x.1) != Some(monitor) {
            continue;
        }
        let bus = fs::canonicalize(e.path().join("ddc"))
            .ok()
            .and_then(|p| p.file_name()?.to_str()?.strip_prefix("i2c-")?.parse::<u32>().ok());
        if let Some(bus) = bus {
            let out = ddc(bus, &["getvcp", "10", "--brief"])?;
            let (l, m) = parse_vcp(&out).ok_or(format!("{monitor}: unexpected DDC reply \"{}\"", out.trim()))?;
            return Ok(saved(Target::Ddc(bus), l, m));
        }
    }
    Err(format!("{monitor}: no DDC bus found"))
}

/// `VCP 10 C 50 100` -> (50, 100)
fn parse_vcp(s: &str) -> Option<(u32, u32)> {
    let f: Vec<&str> = s.lines().find(|l| l.starts_with("VCP 10 C "))?.split_whitespace().collect();
    let (l, m) = (f.get(3)?.parse().ok()?, f.get(4)?.parse().ok()?);
    (m > 0).then_some((l, m))
}

fn path() -> std::path::PathBuf {
    crate::runtime().join("backlights.json")
}
fn load() -> Vec<Saved> {
    fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save(all: &[Saved]) -> Result<(), String> {
    crate::write_atomic(&path(), &serde_json::to_string(all).unwrap())
}

/// Raises each monitor to full. The old level is on disk before each change, so a crash can be undone.
pub fn hold(monitors: &[String]) -> Vec<Saved> {
    let raise = |m: &String| -> Result<Saved, String> {
        let found = find(m)?;
        let mut all = load();
        // Still listed means an earlier restore failed: that older level is the real one.
        let s = match all.iter().find(|x| x.target == found.target) {
            Some(old) => old.clone(),
            None => {
                all.push(found.clone());
                save(&all)?;
                found
            }
        };
        set(&s.target, s.max)?;
        Ok(s)
    };
    monitors.iter().filter_map(|m| raise(m).map_err(|e| eprintln!("backlight: {e}")).ok()).collect()
}

/// Puts every raised backlight back. Any that fail stay on file for the next try.
pub fn release() {
    let all = load();
    if all.is_empty() {
        return;
    }
    let left: Vec<Saved> = all
        .into_iter()
        .filter(|s| set(&s.target, s.level).map_err(|e| eprintln!("backlight: {e}")).is_err())
        .collect();
    if let Err(e) = save(&left) {
        eprintln!("backlight: {e}");
    }
}

/// Software brightness that looks the same as the hardware level we replaced.
pub fn compensation(saved: &[Saved]) -> HashMap<String, f32> {
    saved.iter().map(|s| (s.monitor.clone(), (s.level as f32 / s.max as f32).powf(1.0 / 2.2))).collect()
}

/// True on mains power, and on machines with no battery.
pub fn plugged_in() -> bool {
    let (mut battery, mut online) = (false, false);
    for e in fs::read_dir(sys("power_supply")).into_iter().flatten().flatten() {
        let read = |f: &str| fs::read_to_string(e.path().join(f)).unwrap_or_default();
        match read("type").trim() {
            // Mice and keyboards report as batteries with scope "Device".
            "Battery" => battery |= read("scope").trim() != "Device",
            _ => online |= read("online").trim() == "1",
        }
    }
    online || !battery
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vcp() {
        assert_eq!(parse_vcp("VCP 10 C 50 100\n"), Some((50, 100)));
        assert_eq!(parse_vcp("VCP 10 ERR\n"), None);
        assert_eq!(parse_vcp("VCP 10 C 0 0"), None);
    }
    #[test]
    fn half_light_is_about_73_percent() {
        let s = Saved { monitor: "A".into(), target: Target::Ddc(4), level: 50, max: 100 };
        assert!((compensation(&[s])["A"] - 0.73).abs() < 0.01);
    }
}
