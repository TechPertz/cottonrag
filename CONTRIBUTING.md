# Contributing

Thanks for helping. Small, focused changes are the easiest to review.

## Where things are

| Path | What |
|---|---|
| `core/modes.json` | The looks, shared by both systems |
| `core/paper.frag` | The Hyprland shader, and the reference for the maths |
| `docs/COLOR.md` | That maths in words, with its measured cost |
| `src/` | The Linux program: a small daemon and the `cottonrag` command |
| `omarchy/` | The Omarchy bar panel (QML) |
| `mac/` | The macOS app (Swift) |

## Build and test

```sh
# Linux
cargo test && cargo clippy --all-targets -- -D warnings
./install.sh

# macOS
swift test --package-path mac
mac/build.sh
```

If a look ever gets stuck on your screen, run `cottonrag restore` on Linux, or quit
the app on macOS.

`Cottonrag.app/Contents/MacOS/Cottonrag --render page.png out.png paper` puts a picture
of yours under the macOS filter and saves the result, which is handy for comparing changes.

## Adding a look

Add it to `core/modes.json`. For the Mac app, also add its name to `Mode.order` in
`mac/Sources/CottonragCore/Look.swift` and its label in `Panel.swift`; the Omarchy
panel's labels are in `omarchy/i18n/en.json`. Please attach a before and after picture
of a light page, a dark window and a photo.

## Good to keep in mind

- The screen must always come back: after quitting, crashing or unplugging a monitor.
- Nothing should run while nothing changes. It lives on laptops.
- No network access.
- Say what you tested, and on which system.

## Releasing

Set the version in `Cargo.toml` (then run `cargo check`) and `omarchy/manifest.json`, add
a section to `CHANGELOG.md`, and push a tag such as `v0.2.0`. GitHub builds both systems and
publishes the release only if both succeed.
