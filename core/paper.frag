#version 300 es
// Cottonrag paper shader. Generated: edits are overwritten. Math: docs/COLOR.md
// Nothing here depends on time or pointer position, so Hyprland keeps damage
// tracking and an idle screen costs nothing.
precision highp float;
precision highp int;

in vec2 v_texcoord;
uniform sampler2D tex;
uniform int wl_output;
out vec4 fragColor;

const vec3  PAPER = vec3(@PAPER@);
const vec3  INK = vec3(@INK@);
const float SATURATION = @SATURATION@;
const float LEVELS = @LEVELS@;
const bool  INVERT = @INVERT@;

bool inside(vec2 p, vec4 r, float radius) {
    vec2 d = abs(p - r.xy - r.zw * 0.5) - r.zw * 0.5 + radius;
    return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) <= radius;
}

// Per-monitor. False = leave this pixel alone: the monitor is off the list, or
// the topmost window here is kept in color. p counts pixels from the top left.
bool monitorLook(vec2 uv, out float pitch, out float brightness, out float grainAmount) {
    bool color = false;
    pitch = 0.2; brightness = 1.0; grainAmount = 0.0;
@MONITORS@
    return !color;
}

// Value noise, hashing all four lattice corners at once. Float-only on purpose:
// 32-bit integer multiplies are several times slower on common GPUs.
float noise(vec2 p) {
    vec2 i = floor(p), f = p - i;
    vec4 x = fract(vec4(i.x, i.x + 1.0, i.x, i.x + 1.0) * 0.1031);
    vec4 y = fract(vec4(i.y, i.y, i.y + 1.0, i.y + 1.0) * 0.1030);
    vec4 d = x * (y + 33.33) + y * (x + 33.33) + x * (x + 33.33);
    x += d; y += d;
    vec4 h = fract((x + y) * (x + 0.5));
    f = f * f * (3.0 - 2.0 * f);
    vec2 m = mix(h.xz, h.yw, f.x);
    return mix(m.x, m.y, f.y) - 0.5;
}

// Cotton paper in millimetres, so it is the same physical size on every screen.
float cotton(vec2 mm, float pitch) {
    float tooth = noise(mm / max(0.28, 1.7 * pitch));
    float w = max(0.22, 1.5 * pitch);
    vec2 a = mat2(0.921, 0.389, -0.389, 0.921) * mm;
    vec2 b = mat2(0.540, -0.842, 0.842, 0.540) * mm + 91.7;
    float fibres = noise(a / vec2(1.5, w)) + noise(b / vec2(1.2, w));
    return tooth * 1.0 + fibres * 0.4;
}

float bayer8(ivec2 p) {
    int x = p.x & 7, y = (p.x ^ p.y) & 7, v = 0;
    for (int b = 0; b < 3; b++)
        v = (v << 2) | (((y >> b) & 1) << 1) | ((x >> b) & 1);
    return (float(v) + 0.5) / 64.0 - 0.5;
}

void main() {
    vec4 src = texture(tex, v_texcoord);
    float pitch, brightness, grainAmount;
    if (!monitorLook(v_texcoord, pitch, brightness, grainAmount)) { fragColor = src; return; }

    vec3 c = clamp(src.rgb, 0.0, 1.0);
    ivec2 px = ivec2(gl_FragCoord.xy);
    float dither = bayer8(px);

    // Luminance in linear light, using gamma 2 (close to sRGB and much cheaper).
    // Averaging the encoded values instead would make saturated colors too dark.
    float gray = sqrt(dot(c * c, vec3(0.2126, 0.7152, 0.0722)));
    if (INVERT) { c += 1.0 - 2.0 * gray; gray = 1.0 - gray; }
    c = clamp(mix(vec3(gray), c, SATURATION), 0.0, 1.0);
    if (LEVELS > 1.0) c = clamp(floor(c * (LEVELS - 1.0) + 0.5 + dither * 0.98) / (LEVELS - 1.0), 0.0, 1.0);

    // Black becomes ink, white becomes paper.
    vec3 page = mix(INK, PAPER, c);

    // Grain is added, not multiplied, so photos and dark areas sit on the same
    // sheet as white ones. Mid-tones get the most, like ink taking unevenly to
    // paper; solid ink gets half, which keeps text clean.
    if (grainAmount > 0.0) {
        float take = mix(0.5, 1.0, gray) + 1.4 * gray * (1.0 - gray);
        page += PAPER * (grainAmount * 0.13 * take * cotton(gl_FragCoord.xy * pitch, pitch));
    }

    // Dim last, with sub-step dithering so low brightness does not band.
    fragColor = vec4(clamp(page * brightness + dither / 255.0, 0.0, 1.0), 1.0);
}
