# Building from source

You need those binaries to build:
- FFmpeg, FFprobe : https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/latest (GPL builds, source: https://ffmpeg.org) — GPLv3
- mkvpropedit (MKVToolNix) : https://mkvtoolnix.download — GPLv2

You can also find them in the assets of the releases.

Place them in `bin/` (Windows, `.exe`) or `bin-linux-x64/` (Linux) before building.

| Version | Command |
|---|---|
| Oxytools | `cargo build --release` |
| Oxytools_Pro | `cargo build --release --no-default-features` |

The executable is generated in `target/release/`.
