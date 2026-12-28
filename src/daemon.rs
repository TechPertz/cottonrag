//! Keeps the screen in step with the schedule, focused apps, config and commands.
use crate::look::{parse_clock, Config, Entry, Hold, Mode, State, MIN_BRIGHTNESS};
use crate::session::Session;
use crate::shader::{self, Screen};
use crate::{backlight, hypr, windows};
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
    let file = Config::load()?;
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

    let state = State::load();
    let mut d = Daemon {
        config: state.over(&file),
        file,
        state,
        session: Session::load(),
        shown: None,
        chosen: HashMap::new(),
        tracking: false,
        places: vec![],
        minute: 0,
        light: HashMap::new(),
        holding: false,
        raising: None,
        tx,
        error: None,
        told: String::new(),
    };
    // Left over from a crash: put backlights back before deciding again.
    backlight::release();
    d.refresh();
    d.serve(rx);
    let _ = std::fs::remove_file(status_file());
    let _ = std::fs::remove_file(socket());
    Ok(())
}

/// Current status as JSON, rewritten on every change so a panel can watch it.
fn status_file() -> std::path::PathBuf {
    crate::runtime().join("status.json")
}

/// Status for when no daemon is running.
pub fn idle_status() -> Result<String, String> {
    let file = Config::load()?;
    let mut state = State::load();
    let config = state.over(&file);
    state.enabled = false;
    Ok(describe(&config, &state).to_string())
}

/// The look for this minute, with the user's choices applied.
fn current(config: &Config, state: &State) -> (String, Mode) {
    let (name, mut m) = config.resolve(state.mode.as_ref().unwrap_or(&config.mode), now().0);
    m.levels = state.levels.unwrap_or(m.levels);
    m.texture = state.texture.or(config.texture).unwrap_or(m.texture);
    (name, m)
}

fn brightness(config: &Config, state: &State) -> f32 {
    state.brightness.unwrap_or(config.brightness).clamp(MIN_BRIGHTNESS, 1.0)
}

fn pc(v: f32) -> i32 {
    (v * 100.0).round() as i32
}

fn describe(config: &Config, state: &State) -> Value {
    let (name, m) = current(config, state);
    let modes: Vec<Value> = config
        .mode_names()
        .iter()
        .map(|n| {
            let m = &config.modes[n];
            json!({ "name": n, "about": m.about, "paper": m.paper.hex(), "ink": m.ink.hex(), "saturation": m.saturation })
        })
        .collect();
    json!({
        "enabled": state.enabled, "mode": name,
        "auto": state.mode.as_ref().unwrap_or(&config.mode) == "auto",
        "brightness": pc(brightness(config, state)), "texture": pc(m.texture), "levels": m.levels,
        "invert": state.invert, "calm": config.calm, "instant_workspaces": config.instant_workspaces,
        "filter_cursor": config.filter_cursor, "true_color_video": config.true_color_video,
        "hold_backlight": config.hold_backlight != Hold::Never,
        "schedule": config.schedule, "modes": modes, "autostart": crate::service::enabled(),
        "customized": *state != State { enabled: state.enabled, ..State::default() },
    })
}

struct Daemon {
    /// The config file, and the same with the user's choices on top.
    file: Config,
    config: Config,
    state: State,
    session: Session,
    /// The shader on screen, or None when off.
    shown: Option<String>,
    /// Windows the user switched to color (or back), by address. Forgotten when they close.
    chosen: HashMap<String, bool>,
    /// A window in color is on screen, so its position matters.
    tracking: bool,
    places: Vec<Value>,
    /// Minute of the last full refresh.
    minute: u32,
    light: HashMap<String, f32>,
    holding: bool,
    raising: Option<std::thread::JoinHandle<()>>,
    tx: Sender<Msg>,
    error: Option<String>,
    /// What the status file says.
    told: String,
}

impl Daemon {
    fn serve(&mut self, rx: Receiver<Msg>) {
        // Window events come in bursts, so wait for a short lull before looking.
        let mut look_at: Option<Instant> = None;
        loop {
            let wait = match look_at {
                Some(t) => t.saturating_duration_since(Instant::now()),
                // Hyprland sends no event while a window is dragged or resized.
                None if self.tracking => Duration::from_millis(80),
                None => Duration::from_secs(61 - now().1.min(60) as u64),
            };
            match rx.recv_timeout(wait) {
                Ok(Msg::Command(args, mut s)) => {
                    if args == ["quit"] {
                        self.quit();
                        let _ = s.write_all(br#"{"Ok":"stopped"}"#);
                        return;
                    }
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
                        "activewindowv2" | "workspacev2" | "focusedmonv2" | "activespecialv2" | "openwindow" | "closewindow"
                        | "movewindowv2" | "windowtitlev2" | "changefloatingmode" | "fullscreen" | "pin" | "togglegroup"
                            if self.state.enabled && (!self.chosen.is_empty() || !self.config.true_color_patterns().is_empty()) =>
                        {
                            look_at.get_or_insert(Instant::now() + Duration::from_millis(15));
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
                Ok(Msg::Quit) => return self.quit(),
                Err(RecvTimeoutError::Timeout) => {
                    // Between minutes, tracking only needs one cheap question.
                    if look_at.is_none() && self.tracking && self.minute == now().0 && !self.moved() {
                        continue;
                    }
                    look_at = None;
                    self.refresh();
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Whether any window changed place since the last look.
    fn moved(&mut self) -> bool {
        let Ok(c) = clients() else { return false };
        let places: Vec<Value> = c.iter().map(|c| json!([c["address"], c["at"], c["size"], c["workspace"]["name"]])).collect();
        let changed = places != self.places;
        self.places = places;
        changed
    }

    fn quit(&mut self) {
        self.release();
        if let Err(e) = self.session.clear_options() {
            eprintln!("{e}");
        }
        // Gone before anyone is told we stopped, so a new daemon can start at once.
        let _ = std::fs::remove_file(socket());
    }

    fn refresh(&mut self) {
        self.error = self.apply().err();
        if let Some(e) = &self.error {
            eprintln!("{e}");
        }
        let now = self.status(true);
        if now != self.told && crate::write_atomic(&status_file(), &now).is_ok() {
            self.told = now;
        }
    }

    fn apply(&mut self) -> Result<(), String> {
        self.tracking = false;
        self.minute = now().0;
        if !self.state.enabled {
            self.release();
            if self.shown.take().is_some() || self.session_dirty() {
                self.session.clear_options()?;
            }
            return Ok(());
        }
        let monitors = hypr::json("monitors")?;
        let monitors = monitors.as_array().cloned().unwrap_or_default();
        self.backlights(&monitors);

        let (_, mode) = current(&self.config, &self.state);
        let mut screens: Vec<Screen> = monitors.iter().map(|m| self.screen(m, mode.texture)).collect();
        let patterns = self.config.true_color_patterns();
        if !patterns.is_empty() || !self.chosen.is_empty() {
            let clients = clients()?;
            self.chosen.retain(|a, _| clients.iter().any(|c| windows::address(c) == a));
            let rounding = hypr::get("decoration:rounding")?.as_f64().unwrap_or(0.0) as f32;
            for (s, m) in screens.iter_mut().zip(&monitors) {
                s.windows = windows::rects(m, &clients, &patterns, &self.chosen, rounding);
                self.tracking |= !s.windows.is_empty();
            }
        }
        let source = shader::render(&mode, self.state.invert, &screens);
        if self.shown.as_ref() != Some(&source) {
            self.session.show(&source)?;
            self.shown = Some(source);
        }
        let c = &self.config;
        self.session.hold(c.calm, "animations:enabled", false.into())?;
        self.session.hold(c.calm, "decoration:blur:enabled", false.into())?;
        self.session.hold(c.filter_cursor, "cursor:no_hardware_cursors", 1.into())?;
        self.session.instant_workspaces(c.instant_workspaces)
    }

    fn session_dirty(&self) -> bool {
        hypr::get("decoration:screen_shader")
            .is_ok_and(|v| v.as_str().is_some_and(|s| std::path::Path::new(s).starts_with(crate::runtime())))
    }

    fn screen(&self, m: &Value, texture: f32) -> Screen {
        let f = |k: &str| m[k].as_f64().unwrap_or(0.0) as f32;
        let id = m["id"].as_i64().unwrap_or(-1);
        let name = m["name"].as_str().unwrap_or("");
        let own = self.config.monitor.get(name);
        // Some screens (TVs, virtual outputs) report no size; assume a desktop pitch.
        let pitch = if f("physicalWidth") > 50.0 { f("physicalWidth") / f("width") } else { 0.265 / f("scale").max(0.5) };
        let light = self.light.get(name).copied().unwrap_or(1.0);
        // Odd transforms are quarter turns.
        let turned = m["transform"].as_i64().unwrap_or(0) % 2 == 1;
        Screen {
            id,
            size: if turned { (f("height"), f("width")) } else { (f("width"), f("height")) },
            windows: vec![],
            enabled: own.is_none_or(|o| o.enabled),
            pitch: pitch.clamp(0.03, 1.0),
            brightness: (brightness(&self.config, &self.state) * own.map_or(1.0, |o| o.brightness) * light).clamp(MIN_BRIGHTNESS, 1.0),
            texture: own.and_then(|o| o.texture).unwrap_or(texture),
        }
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
            "refresh" => {}
            "windows" => return self.windows(),
            // The focused window, or one by address. Without on/off it flips.
            "color" => {
                if !self.state.enabled {
                    return Err("paper is off, so everything is already in color".into());
                }
                let clients = clients()?;
                let (want, set) = match arg {
                    Some("on" | "off") => (None, arg),
                    _ => (arg.map(String::from), args.get(2).map(String::as_str)),
                };
                let target = match want {
                    Some(a) => a,
                    None => windows::address(&hypr::json("activewindow")?).to_string(),
                };
                let c = clients.iter().find(|c| windows::address(c) == target).ok_or("no such window")?;
                let v = match set {
                    Some(s) => on_off(s)?,
                    None => !windows::in_color(c, &self.config.true_color_patterns(), &self.chosen),
                };
                self.chosen.insert(target, v);
                self.refresh();
                return match &self.error {
                    Some(e) => Err(e.clone()),
                    None => Ok(format!("{}: {}", c["class"].as_str().unwrap_or("window"), if v { "in color" } else { "filtered" })),
                };
            }
            "status" => return Ok(self.status(arg == Some("--json"))),
            "reload" => {
                self.file = Config::load()?;
                self.config = self.state.over(&self.file);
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
                let names = self.config.mode_names();
                let i = names.iter().position(|n| *n == current(&self.config, &self.state).0).map_or(0, |i| (i + 1) % names.len());
                next.mode = Some(names[i].clone());
                next.enabled = true;
            }
            "brightness" => {
                let s = arg.ok_or("brightness needs a number, like 70, +5 or -5")?;
                let v = if s.starts_with(['+', '-']) {
                    let step: f32 = s.trim_end_matches('%').parse().map_err(|_| format!("\"{s}\" is not a number"))?;
                    brightness(&self.config, &self.state) + step / 100.0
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
            "invert" => {
                next.invert = match arg {
                    None => !next.invert,
                    Some(v) => on_off(v)?,
                }
            }
            "set" => {
                let v = on_off(args.get(2).map(String::as_str).unwrap_or(""))?;
                match arg.unwrap_or("") {
                    "calm" => next.calm = Some(v),
                    "instant-workspaces" => next.instant_workspaces = Some(v),
                    "filter-cursor" => next.filter_cursor = Some(v),
                    "true-color-video" => next.true_color_video = Some(v),
                    "hold-backlight" => next.hold_backlight = Some(v),
                    other => return Err(format!("no setting called \"{other}\"")),
                }
            }
            "schedule" => {
                let mut s = vec![];
                for a in &args[1..] {
                    let (at, mode) = a.split_once('=').ok_or(format!("\"{a}\" should look like 18:00=amber"))?;
                    if mode == "auto" {
                        return Err("a schedule needs real modes, not auto".into());
                    }
                    self.config.check_mode(mode)?;
                    let at = parse_clock(at)?;
                    if s.iter().any(|e: &Entry| e.at == at) {
                        return Err("two schedule entries have the same time".into());
                    }
                    s.push(Entry { at, mode: mode.into() });
                }
                if s.is_empty() {
                    return Err("give at least one entry, like 18:00=amber".into());
                }
                next.schedule = Some(s);
            }
            "reset" => next = State { enabled: next.enabled, ..State::default() },
            other => return Err(format!("no command called \"{other}\". Try `cottonrag help`")),
        }
        if next != self.state {
            next.save()?;
            self.state = next;
            self.config = self.state.over(&self.file);
        }
        self.refresh();
        match &self.error {
            Some(e) => Err(e.clone()),
            None => Ok(self.status(false)),
        }
    }

    /// Windows on screen now, for the panel.
    fn windows(&self) -> Result<String, String> {
        let monitors = hypr::json("monitors")?;
        let (clients, patterns) = (clients()?, self.config.true_color_patterns());
        let mut list = vec![];
        for m in monitors.as_array().into_iter().flatten() {
            for c in windows::stack(m, &clients) {
                list.push(json!({ "address": c["address"], "class": c["class"], "title": c["title"],
                                  "color": windows::in_color(c, &patterns, &self.chosen) }));
            }
        }
        Ok(json!(list).to_string())
    }

    fn status(&self, as_json: bool) -> String {
        let mut v = describe(&self.config, &self.state);
        if as_json {
            v["error"] = json!(self.error);
            return v.to_string();
        }
        if !self.state.enabled {
            return "off".into();
        }
        let mut s = format!(
            "{}{}, brightness {}%, texture {}%",
            v["mode"].as_str().unwrap_or(""),
            if v["auto"] == true { " (auto)" } else { "" },
            v["brightness"],
            v["texture"]
        );
        if v["levels"] != 0 {
            s += &format!(", {} grays", v["levels"]);
        }
        if self.state.invert {
            s += ", inverted";
        }
        s
    }
}

fn clients() -> Result<Vec<Value>, String> {
    Ok(hypr::json("clients")?.as_array().cloned().unwrap_or_default())
}

fn on_off(s: &str) -> Result<bool, String> {
    match s {
        "on" | "true" => Ok(true),
        "off" | "false" => Ok(false),
        _ => Err("say on or off".into()),
    }
}
