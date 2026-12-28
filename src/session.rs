//! Remembers what we changed, on disk, so it can be undone even after a crash.
use crate::{backlight, hypr};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

const SHADER: &str = "decoration:screen_shader";
/// Not a real option: the workspace switch animation, kept beside them.
const WORKSPACES: &str = "@workspaces";

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// Hyprland options we changed, and what they were.
    options: BTreeMap<String, Value>,
    #[serde(skip)]
    flip: bool,
}

fn path() -> PathBuf {
    crate::runtime().join("session.json")
}

fn ours(v: &Value) -> bool {
    v.as_str().is_some_and(|s| std::path::Path::new(s).starts_with(crate::runtime()))
}

impl Session {
    pub fn load() -> Session {
        std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    fn save(&self) -> Result<(), String> {
        crate::write_atomic(&path(), &serde_json::to_string(self).unwrap())
    }

    /// Sets an option, first recording the value to go back to.
    pub fn set(&mut self, option: &str, value: Value) -> Result<(), String> {
        let now = hypr::get(option)?;
        if now == value {
            return Ok(());
        }
        if !ours(&now) {
            self.options.insert(option.into(), now);
            self.save()?;
        }
        hypr::set(option, &value)
    }

    /// Sets a bool or number while `on`, and puts it back when not.
    pub fn hold(&mut self, on: bool, option: &str, value: Value) -> Result<(), String> {
        if on { self.set(option, value) } else { self.unset(option) }
    }

    pub fn instant_workspaces(&mut self, on: bool) -> Result<(), String> {
        if !on {
            return self.unset(WORKSPACES);
        }
        let now = hypr::workspace_animation()?;
        if now["enabled"] == true {
            self.options.insert(WORKSPACES.into(), now);
            self.save()?;
            hypr::set_workspace_animation(&serde_json::json!({ "enabled": false }))?;
        }
        Ok(())
    }

    pub fn unset(&mut self, option: &str) -> Result<(), String> {
        if let Some(old) = self.options.get(option) {
            if option == WORKSPACES {
                hypr::set_workspace_animation(old)?;
            } else {
                hypr::set(option, old)?;
            }
            self.options.remove(option);
            self.save()?;
        }
        Ok(())
    }

    pub fn show(&mut self, source: &str) -> Result<(), String> {
        // Hyprland only recompiles when the path changes, so alternate between two files.
        self.flip = !self.flip;
        let mut file = crate::runtime().join(if self.flip { "paper-a.frag" } else { "paper-b.frag" });
        if hypr::get(SHADER)?.as_str().map(PathBuf::from) == Some(file.clone()) {
            self.flip = !self.flip;
            file = crate::runtime().join(if self.flip { "paper-a.frag" } else { "paper-b.frag" });
        }
        crate::write_atomic(&file, source)?;
        self.set(SHADER, Value::from(file.to_string_lossy().as_ref()))
    }

    pub fn clear_options(&mut self) -> Result<(), String> {
        if ours(&hypr::get(SHADER)?) {
            self.options.entry(SHADER.into()).or_insert_with(|| "".into());
        } else {
            self.options.remove(SHADER);
        }
        let names: Vec<String> = self.options.keys().cloned().collect();
        let failed: Vec<String> = names.iter().filter_map(|n| self.unset(n).err()).collect();
        if failed.is_empty() { Ok(()) } else { Err(failed.join("; ")) }
    }
}

pub fn restore() -> Result<(), String> {
    // Backlights first: they matter even if Hyprland is gone.
    backlight::release();
    let _ = std::fs::remove_file(crate::runtime().join("status.json"));
    Session::load().clear_options()
}
