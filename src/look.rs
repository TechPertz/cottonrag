//! Modes, user config and the schedule: everything that decides how the page looks.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

pub const MIN_BRIGHTNESS: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub struct Rgb(pub [f32; 3]);

impl TryFrom<String> for Rgb {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        let h = s.trim_start_matches('#');
        if h.len() != 6 || !h.is_ascii() {
            return Err(format!("\"{s}\" is not a color like #EDE6D6"));
        }
        let v = u32::from_str_radix(h, 16).map_err(|_| format!("\"{s}\" is not a color like #EDE6D6"))?;
        Ok(Rgb([(v >> 16) & 255, (v >> 8) & 255, v & 255].map(|c| c as f32 / 255.0)))
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    #[serde(default)]
    pub about: String,
    pub paper: Rgb,
    pub ink: Rgb,
    #[serde(default)]
    pub saturation: f32,
    #[serde(default = "half")]
    pub texture: f32,
    #[serde(default)]
    pub levels: u32,
}
fn half() -> f32 {
    0.5
}
fn yes() -> bool {
    true
}

impl Mode {
    fn blend(&self, to: &Mode, t: f32) -> Mode {
        let l = |a: f32, b: f32| a + (b - a) * t;
        let c = |a: Rgb, b: Rgb| Rgb([l(a.0[0], b.0[0]), l(a.0[1], b.0[1]), l(a.0[2], b.0[2])]);
        Mode {
            about: String::new(),
            paper: c(self.paper, to.paper),
            ink: c(self.ink, to.ink),
            saturation: l(self.saturation, to.saturation),
            texture: l(self.texture, to.texture),
            levels: to.levels,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    #[serde(deserialize_with = "clock")]
    pub at: u32,
    pub mode: String,
}
fn clock<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let s = String::deserialize(d)?;
    s.split_once(':')
        .and_then(|(h, m)| Some((h.parse::<u32>().ok()?, m.parse::<u32>().ok()?)))
        .filter(|(h, m)| *h < 24 && *m < 60)
        .map(|(h, m)| h * 60 + m)
        .ok_or_else(|| serde::de::Error::custom(format!("\"{s}\" is not a time like 18:30")))
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Hold {
    Never,
    PluggedIn,
    Always,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Monitor {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "one")]
    pub brightness: f32,
    pub texture: Option<f32>,
}
fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub mode: String,
    pub brightness: f32,
    pub texture: Option<f32>,
    pub fade_minutes: u32,
    pub hold_backlight: Hold,
    pub calm: bool,
    pub filter_cursor: bool,
    pub true_color: Vec<String>,
    pub schedule: Vec<Entry>,
    pub monitor: HashMap<String, Monitor>,
    pub modes: BTreeMap<String, Mode>,
}

impl Default for Config {
    fn default() -> Self {
        let e = |h: u32, m: &str| Entry { at: h * 60, mode: m.into() };
        Config {
            mode: "auto".into(),
            brightness: 1.0,
            texture: None,
            fade_minutes: 30,
            hold_backlight: Hold::Never,
            calm: false,
            filter_cursor: false,
            true_color: vec![],
            schedule: vec![e(7, "paper"), e(18, "amber"), e(22, "ember")],
            monitor: HashMap::new(),
            modes: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        crate::dir("XDG_CONFIG_HOME", ".config").join("cottonrag/config.toml")
    }
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(Self::path()) {
            Ok(s) => Self::parse(&s).map_err(|e| format!("{}: {e}", Self::path().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::parse(""),
            Err(e) => Err(format!("{}: {e}", Self::path().display())),
        }
    }
    pub fn parse(s: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(s).map_err(|e| e.to_string())?;
        let mut modes: BTreeMap<String, Mode> =
            serde_json::from_str(include_str!("../core/modes.json")).map_err(|e| e.to_string())?;
        modes.append(&mut c.modes);
        c.modes = modes;
        c.schedule.sort_by_key(|e| e.at);
        for name in c.schedule.iter().map(|e| &e.mode).chain([&c.mode]) {
            c.check_mode(name)?;
        }
        if c.schedule.is_empty() && c.mode == "auto" {
            return Err("mode is \"auto\" but schedule is empty".into());
        }
        Ok(c)
    }
    pub fn check_mode(&self, name: &str) -> Result<(), String> {
        if name == "auto" || self.modes.contains_key(name) {
            return Ok(());
        }
        let names: Vec<_> = self.modes.keys().map(String::as_str).collect();
        Err(format!("no mode called \"{name}\". Modes: auto, {}", names.join(", ")))
    }

    /// The mode's name and its look at `minute` of the day, part-way through a fade if one is on.
    pub fn resolve(&self, name: &str, minute: u32) -> (String, Mode) {
        if name != "auto" || self.schedule.is_empty() {
            let n = if self.modes.contains_key(name) { name } else { "paper" };
            return (n.into(), self.modes[n].clone());
        }
        let n = self.schedule.len();
        // Before the first entry we are still in yesterday's last one.
        let i = self.schedule.iter().rposition(|e| e.at <= minute).unwrap_or(n - 1);
        let (cur, prev) = (&self.schedule[i], &self.schedule[(i + n - 1) % n]);
        let since = (minute + 1440 - cur.at) % 1440;
        let to = &self.modes[&cur.mode];
        if since >= self.fade_minutes {
            return (cur.mode.clone(), to.clone());
        }
        let t = (since + 1) as f32 / (self.fade_minutes + 1) as f32;
        (cur.mode.clone(), self.modes[&prev.mode].blend(to, t))
    }
}

/// Choices made from the command line. They win over the config and survive restarts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub enabled: bool,
    pub mode: Option<String>,
    pub brightness: Option<f32>,
    pub texture: Option<f32>,
    pub levels: Option<u32>,
    pub invert: bool,
}

impl State {
    fn path() -> PathBuf {
        crate::dir("XDG_STATE_HOME", ".local/state").join("cottonrag/state.json")
    }
    pub fn load() -> State {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        crate::write_atomic(&Self::path(), &serde_json::to_string_pretty(self).unwrap())
    }
}

/// Case-insensitive match where `*` stands for anything.
pub fn glob(pattern: &str, text: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match p.split_first() {
            None => t.is_empty(),
            Some(('*', rest)) => (0..=t.len()).any(|i| go(rest, &t[i..])),
            Some((c, rest)) => t.first() == Some(c) && go(rest, &t[1..]),
        }
    }
    let f = |s: &str| {
        let mut v: Vec<char> = s.to_lowercase().chars().collect();
        v.dedup_by(|a, b| *a == '*' && *b == '*');
        v
    };
    go(&f(pattern), &f(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_wraps_past_midnight_and_fades() {
        let c = Config::parse("").unwrap();
        assert_eq!(c.resolve("auto", 3 * 60).0, "ember");
        assert_eq!(c.resolve("auto", 12 * 60), ("paper".into(), c.modes["paper"].clone()));
        let (name, mid) = c.resolve("auto", 18 * 60 + 15);
        assert_eq!(name, "amber");
        let (a, b) = (c.modes["paper"].paper.0[2], c.modes["amber"].paper.0[2]);
        assert!(mid.paper.0[2] < a && mid.paper.0[2] > b);
        assert_eq!(c.resolve("auto", 18 * 60 + 30).1, c.modes["amber"]);
    }

    #[test]
    fn single_entry_schedule_is_constant() {
        let c = Config::parse("schedule = [{ at = \"09:00\", mode = \"eink\" }]").unwrap();
        for m in [0, 540, 541, 1439] {
            assert_eq!(c.resolve("auto", m).1.paper, c.modes["eink"].paper);
        }
    }

    #[test]
    fn bad_config_is_explained() {
        assert!(Config::parse("mode = \"papr\"").unwrap_err().contains("no mode called"));
        assert!(Config::parse("schedule = [{ at = \"25:00\", mode = \"paper\" }]").unwrap_err().contains("not a time"));
        assert!(Config::parse("brigtness = 1.0").is_err());
        assert!(Config::parse("[modes.x]\npaper = \"#12\"\nink = \"#000000\"").unwrap_err().contains("not a color"));
    }

    #[test]
    fn example_config_parses() {
        Config::parse(include_str!("../contrib/config.example.toml")).unwrap();
    }

    #[test]
    fn globs() {
        assert!(glob("mpv", "MPV"));
        assert!(glob("*youtube*", "Cats - YouTube - Chrome"));
        assert!(!glob("gimp", "gimp-3"));
        assert!(glob("gimp*", "gimp-3"));
    }
}
