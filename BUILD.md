# Building from source

You need those binaries to build:
- FFmpeg, FFprobe : https://ffmpeg.org — GPLv3+ (GPL build, for x264 and x265)
- mkvmerge, mkvpropedit (MKVToolNix) : https://mkvtoolnix.download — GPLv2

You can also find them in the assets of the releases.

Place them in `bin/` (Windows, `.exe`) or `bin-linux-x64/` (Linux) before building.
The workflows check the downloaded binaries against `.github/checksums/`: update the
matching `.sha256` file when an `Assets_*` release changes.

| Version | Command |
|---|---|
| Oxytools | `cargo build --release` |
| Oxytools_Core | `cargo build --release --no-default-features` |

The executable is generated in `target/release/`.

## Android (Oxytools_Core only)
Requires the Android SDK and NDK.
* rustup target add aarch64-linux-android
* cargo install cargo-apk2 --locked
* cargo apk2 build --profile oxytools --lib --no-default-features

Signing uses `CARGO_APK_OXYTOOLS_KEYSTORE` and `CARGO_APK_OXYTOOLS_KEYSTORE_PASSWORD`.

On GitHub, the APK is built by the `Oxytools CI/CD` workflow.

## Fuzzing
Requires Rust nightly, on Linux. No bundled binaries needed.
* cargo install cargo-fuzz --locked
* cargo +nightly fuzz run convert
* cargo +nightly fuzz run names
* cargo +nightly fuzz run renamer

On GitHub, run the `Oxytools Fuzz` workflow manually.
