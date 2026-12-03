#!/bin/sh
# Build FlowForge and install it for the current user.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$here"

cargo build --release -p flowforge-desktop

install -Dm755 target/release/flowforge "$HOME/.local/bin/flowforge"
install -Dm644 packaging/flowforge.svg \
  "$HOME/.local/share/icons/hicolor/scalable/apps/flowforge.svg"
install -Dm644 packaging/flowforge.desktop \
  "$HOME/.local/share/applications/flowforge.desktop"

echo "Installed flowforge to $HOME/.local/bin/flowforge"
