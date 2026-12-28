#!/bin/bash
# Removes what install.sh added. Your settings in ~/.config/cottonrag stay.
set -uo pipefail
bin=~/.local/bin/cottonrag
if [[ -x $bin ]]; then "$bin" autostart off; "$bin" restore; fi
if command -v omarchy >/dev/null; then omarchy plugin remove calebsmith.cottonrag --yes; fi
rm -rf ~/.config/omarchy/plugins/calebsmith.cottonrag ~/.local/state/cottonrag
rm -f "$bin" ~/.local/share/applications/cottonrag.desktop ~/.local/share/icons/hicolor/scalable/apps/cottonrag.svg
echo "Removed."
