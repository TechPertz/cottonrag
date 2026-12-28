//! Which windows stay in true color, and where they are on screen.
use crate::look::glob;
use serde_json::Value;
use std::collections::HashMap;

/// A window rectangle in monitor pixels. `color` false means it covers a window kept in color.
#[derive(Clone, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub color: bool,
}

pub fn address(c: &Value) -> &str {
    c["address"].as_str().unwrap_or("")
}

/// `chosen` is what the user picked per window, by address. Otherwise the app patterns decide.
pub fn in_color(c: &Value, patterns: &[&str], chosen: &HashMap<String, bool>) -> bool {
    if let Some(v) = chosen.get(address(c)) {
        return *v;
    }
    let s = |k: &str| c[k].as_str().unwrap_or("");
    patterns.iter().any(|p| match p.strip_prefix("title:") {
        Some(t) => glob(t, s("title")),
        None => glob(p, s("class")),
    })
}

/// Windows showing on a monitor, bottom to top.
pub fn stack<'a>(monitor: &Value, clients: &'a [Value]) -> Vec<&'a Value> {
    let normal = monitor["activeWorkspace"]["name"].as_str().unwrap_or("");
    let special = monitor["specialWorkspace"]["name"].as_str().unwrap_or("");
    let on_special = |c: &Value| !special.is_empty() && c["workspace"]["name"] == special;
    let mut v: Vec<&Value> = clients
        .iter()
        .filter(|c| c["monitor"] == monitor["id"] && c["mapped"] != false && c["hidden"] != true)
        .filter(|c| c["workspace"]["name"] == normal || on_special(c) || c["pinned"] == true)
        .collect();
    // Hyprland lists windows in stacking order within each layer; the sort keeps that.
    v.sort_by_key(|c| {
        let floating = c["floating"] == true;
        let full = c["fullscreen"].as_i64().unwrap_or(0) > 0;
        (on_special(c), c["pinned"] == true, full && !floating, floating)
    });
    v
}

/// Only what the shader needs: color windows and whatever lies above the lowest of them.
pub fn rects(monitor: &Value, clients: &[Value], patterns: &[&str], chosen: &HashMap<String, bool>, rounding: f32) -> Vec<Rect> {
    let f = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
    let scale = f(&monitor["scale"]).max(0.1);
    stack(monitor, clients)
        .into_iter()
        .map(|c| Rect {
            x: (f(&c["at"][0]) - f(&monitor["x"])) * scale,
            y: (f(&c["at"][1]) - f(&monitor["y"])) * scale,
            w: f(&c["size"][0]) * scale,
            h: f(&c["size"][1]) * scale,
            // 2 is real fullscreen, which has square corners.
            radius: if c["fullscreen"].as_i64().unwrap_or(0) >= 2 { 0.0 } else { rounding * scale },
            color: in_color(c, patterns, chosen),
        })
        .skip_while(|r| !r.color)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn win(a: &str, class: &str, ws: &str, floating: bool) -> Value {
        json!({ "address": a, "class": class, "title": "t", "monitor": 1, "mapped": true, "hidden": false, "floating": floating,
                "pinned": false, "fullscreen": 0, "workspace": { "name": ws }, "at": [3172, 50], "size": [200, 100] })
    }
    fn monitor() -> Value {
        json!({ "id": 1, "x": 3072, "y": 0, "scale": 1.5, "activeWorkspace": { "name": "2" }, "specialWorkspace": { "name": "" } })
    }

    #[test]
    fn covering_windows_stay_filtered() {
        let clients = [win("f", "calc", "2", true), win("b", "foot", "2", false), win("v", "mpv", "2", false), win("o", "mpv", "3", false)];
        let r = rects(&monitor(), &clients, &["mpv"], &HashMap::new(), 8.0);
        // foot is below, the other mpv is on a hidden workspace, the calculator floats above.
        assert_eq!(r.iter().map(|r| r.color).collect::<Vec<_>>(), [true, false]);
        assert_eq!((r[0].x, r[0].y, r[0].w, r[0].radius), (150.0, 75.0, 300.0, 12.0));
    }

    #[test]
    fn choice_beats_pattern() {
        let w = [win("v", "mpv", "2", false), win("b", "foot", "2", false)];
        let chosen = HashMap::from([("v".to_string(), false), ("b".to_string(), true)]);
        assert!(!in_color(&w[0], &["mpv"], &chosen) && in_color(&w[1], &["mpv"], &chosen));
    }
}
