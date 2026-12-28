//! Talks to Hyprland over its two sockets.
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

fn socket(name: &str) -> Result<PathBuf, String> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .map_err(|_| "Hyprland is not running here (HYPRLAND_INSTANCE_SIGNATURE is not set)".to_string())?;
    Ok(crate::runtime_root().join("hypr").join(sig).join(name))
}

pub fn request(cmd: &str) -> Result<String, String> {
    let go = || -> std::io::Result<String> {
        let mut s = UnixStream::connect(socket(".socket.sock").map_err(std::io::Error::other)?)?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.write_all(cmd.as_bytes())?;
        let mut out = String::new();
        s.read_to_string(&mut out)?;
        Ok(out)
    };
    go().map_err(|e| format!("Hyprland: {e}"))
}

pub fn json(cmd: &str) -> Result<Value, String> {
    serde_json::from_str(&request(&format!("j/{cmd}"))?).map_err(|e| format!("Hyprland {cmd}: {e}"))
}

pub fn events() -> Result<UnixStream, String> {
    UnixStream::connect(socket(".socket2.sock")?).map_err(|e| format!("Hyprland events: {e}"))
}

/// Current value of an option, as a JSON string, bool or number.
pub fn get(option: &str) -> Result<Value, String> {
    let v = json(&format!("getoption {option}"))?;
    for key in ["str", "bool", "int", "float"] {
        if let Some(x) = v.get(key) {
            return Ok(if x == "[[EMPTY]]" { Value::from("") } else { x.clone() });
        }
    }
    Err(format!("Hyprland has no option {option}"))
}

/// The Lua form of `a:b = value`, for Hyprland's Lua configs.
fn lua(option: &str, value: &Value) -> String {
    let parts: Vec<&str> = option.split(':').collect();
    let open: String = parts.iter().map(|p| format!("{{ {p} = ")).collect();
    // JSON and Lua agree on literals for the strings we use (paths), bools and numbers.
    format!("hl.config({open}{value}{})", " }".repeat(parts.len()))
}

/// Changes an option until the next config reload.
pub fn set(option: &str, value: &Value) -> Result<(), String> {
    let first = request(&format!("eval {}", lua(option, value)))?;
    if first.trim() == "ok" {
        return Ok(());
    }
    // Older hyprland.conf setups use `keyword` instead.
    let plain = value.as_str().map(String::from).unwrap_or_else(|| value.to_string());
    let second = request(&format!("keyword {option} {plain}"))?;
    if second.trim() == "ok" {
        return Ok(());
    }
    Err(format!("Hyprland refused {option}: {} / {}", first.trim(), second.trim()))
}

/// The workspace switch animation as it is now, for `set_workspace_animation`.
pub fn workspace_animation() -> Result<Value, String> {
    let all = json("animations")?;
    let find = |n: &str| all[0].as_array().and_then(|a| a.iter().find(|x| x["name"] == n)).cloned();
    let own = find("workspaces").ok_or("Hyprland has no workspaces animation")?;
    if own["overridden"] == true {
        return Ok(own);
    }
    // Not set anywhere: it follows the global one.
    find("global").ok_or("Hyprland has no global animation".into())
}

pub fn set_workspace_animation(a: &Value) -> Result<(), String> {
    let on = a["enabled"] == true;
    let (speed, bezier, style) = (a["speed"].as_f64().unwrap_or(0.0), a["bezier"].as_str().unwrap_or(""), a["style"].as_str().unwrap_or(""));
    let (mut lua, mut conf) = (format!("leaf = \"workspaces\", enabled = {on}"), format!("workspaces,{}", on as u8));
    if on && speed > 0.0 {
        let bezier = if bezier.is_empty() { "default" } else { bezier };
        lua += &format!(", speed = {speed}, bezier = {}", Value::from(bezier));
        conf += &format!(",{speed},{bezier}");
        if !style.is_empty() {
            lua += &format!(", style = {}", Value::from(style));
            conf += &format!(",{style}");
        }
    }
    let first = request(&format!("eval hl.animation({{ {lua} }})"))?;
    if first.trim() == "ok" || request(&format!("keyword animation {conf}"))?.trim() == "ok" {
        return Ok(());
    }
    Err(format!("Hyprland refused the workspace animation: {}", first.trim()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn lua_nesting() {
        assert_eq!(
            super::lua("decoration:blur:enabled", &false.into()),
            "hl.config({ decoration = { blur = { enabled = false } } })"
        );
        assert_eq!(super::lua("a:b", &"/x \"y".into()), "hl.config({ a = { b = \"/x \\\"y\" } })");
    }
}
