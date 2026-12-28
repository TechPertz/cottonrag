#!/bin/bash
# Installs cottonrag for this user, plus the bar panel on Omarchy.
# In a source checkout it builds first; in a release download the program is included.
set -euo pipefail
cd "$(dirname "$0")"
if [[ -f Cargo.toml ]]; then cargo build --release --locked; built=target/release/cottonrag; else built=./cottonrag; fi
running=false; cottonrag=~/.local/bin/cottonrag
if [[ -x $cottonrag && -S ${XDG_RUNTIME_DIR:-/run/user/$UID}/cottonrag/sock ]]; then running=true; fi
$running && { "$cottonrag" quit >/dev/null 2>&1 || pkill -TERM -u "$UID" -f '(^|/)cottonrag daemon$' || true; sleep .3; }
install -Dm755 "$built" "$cottonrag"
$running && "$cottonrag" refresh >/dev/null
if command -v omarchy >/dev/null; then
  plugin=~/.config/omarchy/plugins/calebsmith.cottonrag
  mkdir -p "$plugin/i18n"
  install -m644 omarchy/manifest.json omarchy/*.qml "$plugin/"
  install -m644 omarchy/i18n/*.json "$plugin/i18n/"
  install -Dm644 omarchy/cottonrag.desktop ~/.local/share/applications/cottonrag.desktop
  install -Dm644 assets/icon.svg ~/.local/share/icons/hicolor/scalable/apps/cottonrag.svg
  # The shell needs a moment to notice a new plugin.
  omarchy-shell -q shell reloadPlugins
  for _ in {1..20}; do
    placed=$(omarchy bar put calebsmith.cottonrag --section right 2>&1) && break
    sleep .3
  done
  echo "${placed:-Added to the bar.}"
fi
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "Note: ~/.local/bin is not on your PATH." ;; esac
echo "Installed. Try: cottonrag toggle"
