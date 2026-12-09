## Building from source

You need those binaries to build:
- FFmpeg, FFprobe : https://ffmpeg.org — LGPLv2.1+
- mkvpropedit (MKVToolNix) : https://mkvtoolnix.download — GPLv2

You can also find them in the assets of the releases.

| Version | Command |
|---|---|
| Oxytools_full | `cargo build --release` |
| Oxytools_Pro | `cargo pro` |

The executable is generated in `target/release/`.