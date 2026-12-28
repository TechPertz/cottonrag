#!/bin/bash
# Builds and installs cottonrag for this user, plus the bar panel on Omarchy.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release
running=false; cottonrag=~/.local/bin/cottonrag
if [[ -x $cottonrag && -S ${XDG_RUNTIME_DIR:-/run/user/$UID}/cottonrag/sock ]]; then running=true; fi
$running && { "$cottonrag" quit >/dev/null 2>&1 || pkill -TERM -u "$UID" -f '(^|/)cottonrag daemon$' || true; sleep .3; }
install -Dm755 target/release/cottonrag "$cottonrag"
$running && "$cottonrag" refresh >/dev/null
if command -v omarchy >/dev/null; then
  plugin=~/.config/omarchy/plugins/calebsmith.cottonrag
  mkdir -p "$plugin/i18n"
  install -m644 omarchy/manifest.json omarchy/Panel.qml "$plugin/"
  install -m644 omarchy/i18n/*.json "$plugin/i18n/"
  install -Dm644 omarchy/cottonrag.desktop ~/.local/share/applications/cottonrag.desktop
  omarchy bar put calebsmith.cottonrag --section right
fi
echo "Installed. Try: cottonrag toggle"
