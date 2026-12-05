#!/usr/bin/env bash
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
app_id=io.github.Promethyxx.OxytoolsFull
runtime=26.08
out="$root/target/flatpak"

sudo dnf install -y flatpak flatpak-builder curl
mkdir -p "$root/bin-linux-x64" "$out"

for f in ffmpeg ffprobe mkvpropedit; do
  curl -fL -o "$root/bin-linux-x64/$f" "https://github.com/Promethyxx/Oxytools/releases/download/Assets_Linux_x64/$f"
  chmod +x "$root/bin-linux-x64/$f"
done

cd "$out"

cat > app.desktop <<DESKTOP
[Desktop Entry]
Type=Application
Name=Oxytools full
Exec=oxytools
Icon=$app_id
StartupWMClass=$app_id
Categories=AudioVideo;Utility;
Terminal=false
DESKTOP

cat > manifest.yaml <<YAML
app-id: $app_id
runtime: org.freedesktop.Platform
runtime-version: '$runtime'
sdk: org.freedesktop.Sdk
sdk-extensions:
  - org.freedesktop.Sdk.Extension.rust-stable
command: oxytools
finish-args:
  - --share=ipc
  - --share=network
  - --socket=x11
  - --socket=wayland
  - --device=dri
  - --filesystem=host
modules:
  - name: oxytools
    buildsystem: simple
    build-options:
      append-path: /usr/lib/sdk/rust-stable/bin
      build-args:
        - --share=network
      env:
        CARGO_HOME: /run/build/oxytools/cargo
    build-commands:
      - cargo build --release
      - install -Dm755 target/release/Oxytools /app/bin/oxytools
      - install -Dm644 app.desktop /app/share/applications/$app_id.desktop
      - install -Dm644 assets/Oxytools_icon.png /app/share/icons/hicolor/512x512/apps/$app_id.png
    sources:
      - type: dir
        path: $root
        skip:
          - target
          - .git
      - type: file
        path: app.desktop
YAML

flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak-builder --user --install --force-clean --install-deps-from=flathub build manifest.yaml

flatpak run --env=RUST_BACKTRACE=1 "$app_id" > local_run.txt 2>&1 || echo "exit code $?" >> local_run.txt
echo "$out/local_run.txt"
