# Changelog

## 0.1.0

The first release. Cottonrag makes your whole screen look like paper, on Linux and macOS.

![A desktop turned to paper, with one corner peeled back](https://raw.githubusercontent.com/fyresmith/cottonrag/v0.1.0/docs/images/hero.webp)

### What's in it

- **Seven looks:** Paper, Matte, E-ink, Sunset, Amber, Ember and Red.
- **Real grain:** a still cotton texture, the same physical size on every display, visible in photos and dark windows too.
- **Follow the day:** looks fade into one another on a schedule you set.
- **Windows in color:** keep any window in full color while everything else is paper.
- **A panel in your bar:** in the macOS menu bar, and in the bar on Omarchy.
- **A full command line** on Linux, with your own looks in a config file.
- **Private:** no network code, no account, and no screen recording permission.

### Which file do I need?

| System | File |
|---|---|
| macOS 14 or later, Apple silicon or Intel | `Cottonrag-0.1.0-macos.zip` |
| Linux with Hyprland, 64-bit Intel or AMD | `cottonrag-0.1.0-linux-x86_64.tar.gz` |

**macOS:** unzip, move Cottonrag to Applications and open it. It isn't notarized by Apple, so macOS will refuse the first time: go to **System Settings → Privacy & Security** and choose **Open Anyway**.

**Linux:** unpack it and run `./install.sh`. No root needed.

### Known limits

- The color area can trail a window for a moment while you drag it.
- Fewer gray levels, backlight hold and your own looks are Linux only for now.
- The macOS filter uses private system classes, so a future macOS could break it.
- KDE and GNOME aren't supported yet.

Found something? [Open an issue](https://github.com/fyresmith/cottonrag/issues/new/choose) or [say hello](https://github.com/fyresmith/cottonrag/discussions).
