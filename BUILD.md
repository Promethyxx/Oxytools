# Building from source

You need those binaries to build:
- FFmpeg, FFprobe : https://ffmpeg.org — GPLv3+ (GPL build, for x264 and x265)
- mkvmerge, mkvpropedit (MKVToolNix) : https://mkvtoolnix.download — GPLv2

You can also find them in the assets of the releases.

Place them in `bin/` (Windows, `.exe`) or `bin-linux-x64/` (Linux) before building.

| Version | Command |
|---|---|
| Oxytools | `cargo build --release` |
| Oxytools_Pro | `cargo build --release --no-default-features` |

The executable is generated in `target/release/`.

## Fuzzing
Requires Rust nightly, on Linux. No bundled binaries needed.
* cargo install cargo-fuzz --locked
* cargo +nightly fuzz run convert
* cargo +nightly fuzz run names
* cargo +nightly fuzz run renamer

On GitHub, run the `Oxytools Fuzz` workflow manually.
