# How the page is made

The same steps on every platform. `core/modes.json` holds the modes and
`core/paper.frag` is the reference implementation. Values are 0 to 1, in the
screen's own encoding unless noted.

1. **Gray:** `gray = sqrt(0.2126 r² + 0.7152 g² + 0.0722 b²)`. This is luminance
   in linear light, with gamma 2 standing in for the sRGB curve.
2. **Invert** (optional): flips lightness, keeps hue.
3. **Saturation:** mix from gray back toward the original color.
4. **Levels** (optional): round to N steps with an 8×8 ordered dither.
5. **Page:** `ink + (paper - ink) × value`, per channel. Black becomes ink, white
   becomes paper.
6. **Grain:** add `paper × texture × 0.13 × take × cotton`, where
   `take = 0.5 + 0.5 gray + 1.4 gray (1 - gray)`. Adding rather than multiplying
   keeps the texture visible in photos and dark areas. Mid-tones get the most.
   The grain is one layer of tooth and two of crossed fibres, laid out in
   millimetres, so it is the same physical size on every screen. It never moves.
7. **Brightness:** multiply, then add a dither of under one 8-bit step so dimmed
   gradients do not band.

**Held backlight:** hardware level `L` (0 to 1) becomes a picture brightness of
`L^(1/2.2)`, which gives about the same light.

## macOS

The same page, saturation and invert steps as one color matrix, so gray is taken
in the screen's encoding (without the square root in step 1) and strong colors
come out slightly darker. Grain is a repeating 1024-pixel tile added at an even
strength (`take` is 0.85), and there are no levels or dither.

## Cost

Measured on a Ryzen integrated GPU (Lucienne) with one 3840×2160 screen fully
redrawing at 60 fps: the shader added about 7 points of GPU use with grain, and
nothing measurable with `texture 0`. Expect a few points of noise. An earlier
version with integer hashing added about 18, so the noise uses floats only.
