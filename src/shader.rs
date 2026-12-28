//! Fills in the shader template.
use crate::look::{Mode, Rgb};
use crate::windows::Rect;

pub struct Screen {
    pub id: i64,
    pub enabled: bool,
    /// Millimetres per pixel.
    pub pitch: f32,
    pub brightness: f32,
    pub texture: f32,
    /// Pixels, as you see it (after rotation).
    pub size: (f32, f32),
    /// Bottom to top.
    pub windows: Vec<Rect>,
}

pub fn render(mode: &Mode, invert: bool, screens: &[Screen]) -> String {
    let v = |c: Rgb| format!("{:.5}, {:.5}, {:.5}", c.0[0], c.0[1], c.0[2]);
    let mut m = String::new();
    for s in screens {
        m += &if s.enabled {
            let mut b = format!(
                "    if (wl_output == {}) {{\n        pitch = {:.5}; brightness = {:.5}; grainAmount = {:.5};\n",
                s.id, s.pitch, s.brightness, s.texture.clamp(0.0, 1.0)
            );
            if !s.windows.is_empty() {
                b += &format!("        vec2 p = uv * vec2({:.1}, {:.1});\n", s.size.0, s.size.1);
            }
            for w in &s.windows {
                b += &format!(
                    "        if (inside(p, vec4({:.1}, {:.1}, {:.1}, {:.1}), {:.1})) color = {};\n",
                    w.x, w.y, w.w, w.h, w.radius, w.color
                );
            }
            b + "    }\n"
        } else {
            format!("    if (wl_output == {}) return false;\n", s.id)
        };
    }
    include_str!("../core/paper.frag")
        .replace("@PAPER@", &v(mode.paper))
        .replace("@INK@", &v(mode.ink))
        .replace("@SATURATION@", &format!("{:.5}", mode.saturation.clamp(0.0, 1.0)))
        .replace("@LEVELS@", &format!("{:.1}", mode.levels as f32))
        .replace("@INVERT@", if invert { "true" } else { "false" })
        .replace("@MONITORS@", &m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Config;

    /// Every built-in mode must be valid GLSL. Skipped if glslangValidator is missing.
    #[test]
    fn modes_compile() {
        let win = |color| Rect { x: 10.0, y: -5.0, w: 300.0, h: 200.0, radius: 8.0, color };
        let dir = std::env::temp_dir().join(format!("cottonrag-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, mode) in &Config::parse("").unwrap().modes {
            let src = render(mode, name == "eink", &[
                Screen { id: 0, enabled: true, pitch: 0.146, brightness: 0.8, texture: 0.5, size: (3840.0, 2160.0), windows: vec![win(true), win(false)] },
                Screen { id: 1, enabled: false, pitch: 0.2, brightness: 1.0, texture: 0.0, size: (1920.0, 1080.0), windows: vec![] },
            ]);
            assert!(!src.contains('@'), "unfilled placeholder in {name}");
            // Either uniform would make Hyprland redraw everything, every frame.
            assert!(!src.contains("uniform float time") && !src.contains("pointer_"));
            let f = dir.join(format!("{name}.frag"));
            std::fs::write(&f, src).unwrap();
            match std::process::Command::new("glslangValidator").arg(&f).output() {
                Ok(o) => assert!(o.status.success(), "{name}: {}", String::from_utf8_lossy(&o.stdout)),
                Err(_) => eprintln!("glslangValidator not found, skipping"),
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
