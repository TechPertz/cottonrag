//! Keeps the screen in step with the schedule, focused apps, config and commands.
use crate::look::{glob, Config, Hold, State, MIN_BRIGHTNESS};
use crate::session::Session;
use crate::shader::{self, Screen};
use crate::{backlight, hypr};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

enum Msg {
    Command(Vec<String>, UnixStream),
    Hyprland(String),
    HyprlandGone,
    /// Result of raising the backlights: who was raised, and from what.
    Held(Vec<backlight::Saved>),
    Quit,
}

fn socket() -> std::path::PathBuf {
    crate::runtime().join("sock")
}

/// Sends a command to the daemon. None if it is not running.
pub fn send(args: &[String]) -> Option<Result<String, String>> {
    let mut s = UnixStream::connect(socket()).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(15))).ok()?;
    s.write_all((serde_json::to_string(args).unwrap() + "\n").as_bytes()).ok()?;
    let mut out = String::new();
    if let Err(e) = s.read_to_string(&mut out) {
        return Some(Err(format!("no answer from the daemon: {e}")));
    }
    match serde_json::from_str::<Result<String, String>>(&out) {
        Ok(r) => Some(r),
        Err(_) => Some(Err("no answer from the daemon".into())),
    }
}

/// (minutes since midnight, seconds into the minute), local time.
fn now() -> (u32, u32) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        ((tm.tm_hour * 60 + tm.tm_min) as u32, tm.tm_sec as u32)
    }
}

pub fn run() -> Result<(), String> {
    let config = Config::load()?;
    std::fs::create_dir_all(crate::runtime()).map_err(|e| e.to_string())?;
    if UnixStream::connect(socket()).is_ok() {
        return Err("already running".into());
    }
    let _ = std::fs::remove_file(socket());
    let events = hypr::events()?;
    let listener = UnixListener::bind(socket()).map_err(|e| format!("{}: {e}", socket().display()))?;
    let (tx, rx) = mpsc::channel();

    let t = tx.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(events).lines().map_while(Result::ok) {
            let _ = t.send(Msg::Hyprland(line));
        }
        let _ = t.send(Msg::HyprlandGone);
    });
    let t = tx.clone();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            let mut line = String::new();
            if BufReader::new(&s).read_line(&mut line).is_ok() {
                if let Ok(args) = serde_json::from_str(&line) {
                    let _ = t.send(Msg::Command(args, s));
                }
            }
        }
    });
    let t = tx.clone();
    let mut signals = signal_hook::iterator::Signals::new([libc::SIGTERM, libc::SIGINT, libc::SIGHUP]).map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        if signals.forever().next().is_some() {
            let _ = t.send(Msg::Quit);
        }
    });

    let mut d = Daemon {
        config,
        state: State::load(),
        session: Session::load(),
        shown: None,
        exempt: vec![],
        light: HashMap::new(),
        holding: false,
        raising: None,
        tx,
        error: None,
    };
    // Left over from a crash: put backlights back before deciding again.
    backlight::release();
    d.refresh();
    d.serve(rx);
    let _ = std::fs::remove_file(socket());
    Ok(())
}

struct Daemon {
    config: Config,
    state: State,
    session: Session,
    /// The shader on screen, or None when off.
    shown: Option<String>,
    /// Monitors left in true color because of the app on them.
    exempt: Vec<i64>,
    light: HashMap<String, f32>,
    holding: bool,
    raising: Option<std::thread::JoinHandle<()>>,
    tx: Sender<Msg>,
    error: Option<String>,
}

impl Daemon {
    fn serve(&mut self, rx: Receiver<Msg>) {
        // Window events come in bursts, so wait for a short lull before looking.
        let mut look_at: Option<Instant> = None;
        loop {
            let wait = match look_at {
                Some(t) => t.saturating_duration_since(Instant::now()),
                None => Duration::from_secs(61 - now().1.min(60) as u64),
            };
            match rx.recv_timeout(wait) {
                Ok(Msg::Command(args, mut s)) => {
                    let r = self.command(&args);
                    let _ = s.write_all(serde_json::to_string(&r).unwrap().as_bytes());
                }
                Ok(Msg::Hyprland(line)) => {
                    let name = line.split(">>").next().unwrap_or("");
                    match name {
                        // A reload resets options, including ours.
                        "configreloaded" => {
                            self.shown = None;
                            self.refresh();
                        }
                        "monitoraddedv2" | "monitorremovedv2" => {
                            look_at = Some(Instant::now() + Duration::from_millis(400));
                        }
                        "activewindowv2" | "workspacev2" | "focusedmonv2" | "activespecialv2" | "closewindow"
                        | "movewindowv2" | "windowtitlev2"
                            if !self.config.true_color.is_empty() =>
                        {
                            look_at.get_or_insert(Instant::now() + Duration::from_millis(60));
                        }
                        _ => {}
                    }
                }
                Ok(Msg::Held(saved)) => {
                    // Switched off while the monitors were still being raised.
                    if self.holding {
                        self.light = backlight::compensation(&saved);
                    }
                    self.refresh();
                }
                Ok(Msg::HyprlandGone) => {
                    self.release();
                    return;
                }
                Ok(Msg::Quit) => {
                    self.release();
                    if let Err(e) = self.session.clear_options() {
                        eprintln!("{e}");
                    }
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {
                    look_at = None;
                    self.refresh();
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn refresh(&mut self) {
        self.error = self.apply().err();
        if let Some(e) = &self.error {
            eprintln!("{e}");
        }
    }

    fn apply(&mut self) -> Result<(), String> {
        if !self.state.enabled {
            self.release();
            if self.shown.take().is_some() || self.session_dirty() {
                self.session.clear_options()?;
            }
            return Ok(());
        }
        let monitors = hypr::json("monitors")?;
        let monitors = monitors.as_array().cloned().unwrap_or_default();
        self.exempt = if self.config.true_color.is_empty() { vec![] } else { self.find_exempt(&monitors)? };
        self.backlights(&monitors);

        let (_, mode) = self.mode();
        let screens: Vec<Screen> = monitors.iter().map(|m| self.screen(m, mode.texture)).collect();
        let source = shader::render(&mode, self.state.invert, &screens);
        if self.shown.as_ref() == Some(&source) {
            return Ok(());
        }
        self.session.show(&source)?;
        self.shown = Some(source);
        if self.config.calm {
            self.session.set("animations:enabled", false.into())?;
            self.session.set("decoration:blur:enabled", false.into())?;
        }
        if self.config.filter_cursor {
            self.session.set("cursor:no_hardware_cursors", 1.into())?;
        }
        Ok(())
    }

    fn session_dirty(&self) -> bool {
        hypr::get("decoration:screen_shader")
            .is_ok_and(|v| v.as_str().is_some_and(|s| std::path::Path::new(s).starts_with(crate::runtime())))
    }

    fn mode(&self) -> (String, crate::look::Mode) {
        let name = self.state.mode.as_ref().unwrap_or(&self.config.mode);
        let (name, mut m) = self.config.resolve(name, now().0);
        if let Some(l) = self.state.levels {
            m.levels = l;
        }
        if let Some(t) = self.state.texture.or(self.config.texture) {
            m.texture = t;
        }
        (name, m)
    }

    fn brightness(&self) -> f32 {
        self.state.brightness.unwrap_or(self.config.brightness).clamp(MIN_BRIGHTNESS, 1.0)
    }

    fn screen(&self, m: &Value, texture: f32) -> Screen {
        let f = |k: &str| m[k].as_f64().unwrap_or(0.0) as f32;
        let id = m["id"].as_i64().unwrap_or(-1);
        let name = m["name"].as_str().unwrap_or("");
        let own = self.config.monitor.get(name);
        // Some screens (TVs, virtual outputs) report no size; assume a desktop pitch.
        let pitch = if f("physicalWidth") > 50.0 { f("physicalWidth") / f("width") } else { 0.265 / f("scale").max(0.5) };
        let light = self.light.get(name).copied().unwrap_or(1.0);
        Screen {
            id,
            enabled: own.is_none_or(|o| o.enabled) && !self.exempt.contains(&id),
            pitch: pitch.clamp(0.03, 1.0),
            brightness: (self.brightness() * own.map_or(1.0, |o| o.brightness) * light).clamp(MIN_BRIGHTNESS, 1.0),
            texture: own.and_then(|o| o.texture).unwrap_or(texture),
        }
    }

    /// Monitors whose most recently focused visible window is a true-color app.
    fn find_exempt(&self, monitors: &[Value]) -> Result<Vec<i64>, String> {
        let clients = hypr::json("clients")?;
        let clients = clients.as_array().cloned().unwrap_or_default();
        let is_match = |c: &Value| {
            let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
            self.config.true_color.iter().any(|p| match p.strip_prefix("title:") {
                Some(t) => glob(t, &s("title")),
                None => glob(p, &s("class")),
            })
        };
        Ok(monitors
            .iter()
            .filter(|m| {
                let special = m["specialWorkspace"]["name"].as_str().unwrap_or("");
                let shown = if special.is_empty() { m["activeWorkspace"]["name"].as_str().unwrap_or("") } else { special };
                clients
                    .iter()
                    .filter(|c| c["workspace"]["name"] == shown && c["mapped"] != false)
                    .min_by_key(|c| c["focusHistoryID"].as_i64().unwrap_or(i64::MAX))
                    .is_some_and(is_match)
            })
            .filter_map(|m| m["id"].as_i64())
            .collect())
    }

    fn backlights(&mut self, monitors: &[Value]) {
        let want = match self.config.hold_backlight {
            Hold::Never => false,
            Hold::PluggedIn => backlight::plugged_in(),
            Hold::Always => true,
        };
        if !want {
            return self.release();
        }
        if self.holding {
            return;
        }
        self.holding = true;
        let names: Vec<String> = monitors
            .iter()
            .filter_map(|m| m["name"].as_str())
            .filter(|n| self.config.monitor.get(*n).is_none_or(|o| o.enabled))
            .map(String::from)
            .collect();
        let tx = self.tx.clone();
        // DDC is slow, so this must not hold up the screen.
        self.raising = Some(std::thread::spawn(move || {
            let _ = tx.send(Msg::Held(backlight::hold(&names)));
        }));
    }

    fn release(&mut self) {
        if !std::mem::take(&mut self.holding) {
            return;
        }
        // Let a raise in progress finish, or it would undo this.
        if let Some(t) = self.raising.take() {
            let _ = t.join();
        }
        self.light.clear();
        backlight::release();
    }

    fn command(&mut self, args: &[String]) -> Result<String, String> {
        let arg = args.get(1).map(String::as_str);
        let percent = |s: Option<&str>, what: &str| -> Result<f32, String> {
            let n: f32 = s.and_then(|s| s.trim_end_matches('%').parse().ok()).ok_or(format!("{what} needs a number from 0 to 100"))?;
            if (0.0..=100.0).contains(&n) { Ok(n / 100.0) } else { Err(format!("{what} goes from 0 to 100")) }
        };
        let mut next = self.state.clone();
        match args.first().map(String::as_str).unwrap_or("") {
            "ping" => return Ok("ok".into()),
            "status" => return Ok(self.status(arg == Some("--json"))),
            "reload" => {
                self.config = Config::load()?;
                // Start over so options turned off in the config are put back.
                self.release();
                self.session.clear_options()?;
                self.shown = None;
            }
            "toggle" => next.enabled = !next.enabled,
            "off" => next.enabled = false,
            "on" => {
                next.enabled = true;
                if let Some(m) = arg {
                    self.config.check_mode(m)?;
                    next.mode = Some(m.into());
                }
            }
            "mode" => {
                let m = arg.ok_or("which mode? See `cottonrag modes`")?;
                self.config.check_mode(m)?;
                next.mode = Some(m.into());
                next.enabled = true;
            }
            "next" => {
                let names: Vec<&String> = self.config.modes.keys().collect();
                let i = names.iter().position(|n| **n == self.mode().0).map_or(0, |i| (i + 1) % names.len());
                next.mode = Some(names[i].clone());
                next.enabled = true;
            }
            "brightness" => {
                let s = arg.ok_or("brightness needs a number, like 70, +5 or -5")?;
                let v = if s.starts_with(['+', '-']) {
                    let step: f32 = s.trim_end_matches('%').parse().map_err(|_| format!("\"{s}\" is not a number"))?;
                    self.brightness() + step / 100.0
                } else {
                    percent(arg, "brightness")?
                };
                if !v.is_finite() {
                    return Err(format!("\"{s}\" is not a number"));
                }
                next.brightness = Some(v.clamp(MIN_BRIGHTNESS, 1.0));
            }
            "texture" => next.texture = Some(percent(arg, "texture")?),
            "levels" => {
                let n: u32 = arg.and_then(|s| s.parse().ok()).ok_or("levels needs a number, like 16")?;
                if n == 1 || n > 64 {
                    return Err("levels goes from 2 to 64, or 0 for smooth".into());
                }
                next.levels = Some(n);
            }
            "invert" => next.invert = !next.invert,
            "reset" => next = State { enabled: next.enabled, ..State::default() },
            other => return Err(format!("no command called \"{other}\". Try `cottonrag help`")),
        }
        if next != self.state {
            next.save()?;
            self.state = next;
        }
        self.refresh();
        match &self.error {
            Some(e) => Err(e.clone()),
            None => Ok(self.status(false)),
        }
    }

    fn status(&self, as_json: bool) -> String {
        let (name, m) = self.mode();
        let auto = self.state.mode.as_ref().unwrap_or(&self.config.mode) == "auto";
        let pc = |v: f32| (v * 100.0).round() as i32;
        if as_json {
            return json!({
                "enabled": self.state.enabled, "mode": name, "auto": auto,
                "brightness": pc(self.brightness()), "texture": pc(m.texture), "levels": m.levels,
                "invert": self.state.invert, "true_color_monitors": self.exempt,
                "holding_backlight": self.holding, "error": self.error,
            })
            .to_string();
        }
        if !self.state.enabled {
            return "off".into();
        }
        let mut s = format!("{name}{}, brightness {}%, texture {}%", if auto { " (auto)" } else { "" }, pc(self.brightness()), pc(m.texture));
        if m.levels > 0 {
            s += &format!(", {} grays", m.levels);
        }
        if self.state.invert {
            s += ", inverted";
        }
        s
    }
}
