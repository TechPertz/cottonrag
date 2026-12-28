#!/bin/bash
# Makes dist/cottonrag-VERSION-linux-x86_64.tar.gz: the program, the Omarchy panel, install.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=cottonrag-$version-linux-$(uname -m)
cargo build --release --locked
rm -rf "dist/$name" && mkdir -p "dist/$name/assets" "dist/$name/contrib"
cp target/release/cottonrag install.sh uninstall.sh README.md LICENSE "dist/$name/"
cp assets/icon.svg "dist/$name/assets/"
cp contrib/config.example.toml "dist/$name/contrib/"
cp -r omarchy "dist/$name/"
tar -C dist --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"
echo "dist/$name.tar.gz"
