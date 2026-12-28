# Cottonrag

Makes your screen look like paper: soft whites, dark ink instead of black, and a
fine cotton grain. Whole desktop, every app, full refresh rate. Free and open source.

![Paper mode on a white page and a dark editor](docs/paper.png)

**Works today:** Linux with Hyprland. **Planned:** macOS, then KDE and GNOME.

## Install

```sh
./install.sh        # builds, installs to ~/.local/bin, and adds the Omarchy panel
cottonrag toggle
```

## The panel (Omarchy)

A page icon in the bar. Click it for modes, schedule, grain, brightness and
everything else; right-click to turn paper on or off. Arrow keys, Enter and
Escape work too. It is also in the app launcher as Cottonrag. On other desktops,
use the command.

## Use

```sh
cottonrag toggle            # on / off
cottonrag mode eink         # paper matte eink sunset amber ember red, or auto
cottonrag next              # step through modes
cottonrag brightness -5     # dim the picture, not the backlight
cottonrag texture 30        # grain strength
cottonrag invert            # for dark themes
cottonrag color             # keep the focused window in true color (again to undo)
cottonrag autostart on      # start at login
cottonrag restore           # put the screen back if anything goes wrong
```

`auto` (the default) moves slowly between modes: paper by day, amber from 18:00,
ember from 22:00. Change this and everything else in
`~/.config/cottonrag/config.toml`; start from [the example](contrib/config.example.toml).

Key bindings for a Lua Hyprland config (`hyprland.lua`):

```lua
hl.bind("SUPER + CTRL + Y", hl.dsp.exec_cmd("cottonrag toggle"))
```

or for `hyprland.conf`: `bind = SUPER CTRL, Y, exec, cottonrag toggle`

## Good to know

- **Screenshots and screen sharing keep true colors.** Hyprland leaves screen
  shaders out of captures.
- **Photos and video:** any window can skip the filter. Switch one in the panel,
  or list apps under `true_color`. The mask follows the window's final position,
  so it runs slightly ahead of open, close and slide animations. Menus and panels
  drawn over such a window are in color too. `matte` mode keeps color everywhere.
- **Sliding:** the grain stays still while things move under it. "Switch
  workspaces instantly" in the panel removes the most noticeable case.
- **Dark themes** give dark gray pages. Use a light theme, or `cottonrag invert`.
- **Night light stacks.** Turn off hyprsunset or similar, or colors shift twice.
- **The mouse pointer** is drawn by the hardware and is not filtered unless you
  set `filter_cursor = true`.
- **Cost:** only changed parts of the screen are redrawn, so a still page is
  nearly free. Full-screen motion is not: see [docs/COLOR.md](docs/COLOR.md).
  `texture 0` removes most of it.

## Flicker

Some screens dim by switching the backlight on and off quickly (PWM).
`hold_backlight` keeps the backlight at 100% and dims the picture to match
instead. The old level is saved first and comes back when you turn Cottonrag off.
It uses more power and lowers contrast, so leave it off if your screen is
flicker-free. It cannot fix a screen that flickers at full brightness.

Cottonrag is about comfort and looks. It makes no medical claims, and it cannot
make a backlit screen reflective like real e-ink.

## License

MIT
