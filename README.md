# Oxytools_full & Oxytools_Office

![Oxytools Logo](assets/oxytools_dark.png)

[![License](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE.MD)
[![Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](https://www.rust-lang.org/)

# Oxytools

Oxytools_full is a Rust portable GUI toolkit that brings together a collection of tools such as conversion, renaming, tagging, and scraping, with bundled binaries (ffmpeg, ffprobe, mkvpropedit).

Oxytools_Office is a restricted version of Oxytools_full with fewer modules, and does not include an API or network connectivity. It is designed for professional use.

---

## Languages supported
- English
- French

---

## Modules and key differences

| Differences | Oxytools_full | Oxytools_Office |
|--------|:-----:|:----------:|
| Archives (7Z, TAR, ZIP) | ✅ | ✅ |
| Audio (AAC, FLAC, MP3, OGG) | ✅ | ❌ |
| Documents (DOCX, HTML, MD, LaTeX, ODT, PDF...) | ✅ | ✅ |
| File renamer (case, find, insert, numbering, replace...) | ✅ | ✅ |
| Pictures (JPG, JXL, PNG, WebP…) | ✅ | ✅ |
| Scraper (Fanart, TMDB) | ✅ | ❌ |
| Tagger (MKV tagging) | ✅ | ❌ |
| Video (mkv, mp4, webm) | ✅ | ❌ |
| Bundled binaries (ffmpeg, ffprobe, mkvpropedit) | ✅ | ❌ |
| Internet access | ✅ | ❌ |

---

## Platforms

|| Linux x64 (Flatpak) | Windows x64 |
|---|:---:|:---:|
| Oxytools_full | ✅ | ✅ |
| Oxytools_Office | ✅ | ✅ |

---

## Building from source

You need those binaries to build:
- FFmpeg, FFprobe : https://ffmpeg.org — LGPLv2.1+
- mkvpropedit (MKVToolNix) : https://mkvtoolnix.download — GPLv2

You can also find them in the assets of the releases.

| Version | Command |
|---|---|
| Oxytools_full | `cargo build --release` |
| Oxytools_Office | `cargo office` |

The executable is generated in `target/release/`.

---

## Quick Start

1. Download the latest release from [Releases](../../releases)
2. Run it:
   - Windows: run the `.exe` - no installation needed
   - Windows 11 context menu (full version): extract `Oxytools_full_Win-x64.zip` to a permanent folder, run `Oxytools.exe`, then add the menu from Settings (requires a signed release)
   - Linux: install the Flatpak with `flatpak install --user Oxytools_full_Lin-x64.flatpak`, then run `flatpak run io.github.Promethyxx.OxytoolsFull` (`OxytoolsOffice` for Oxytools_Office)
3. Drop your files or browse to select them
4. Choose your output format
5. Click "Execute"

---

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

| Role | Member |
|---|---|
| Author | [Promethyxx](https://github.com/Promethyxx) |
| Reviewer | [Promethyxx](https://github.com/Promethyxx) |
| Approver | [Promethyxx](https://github.com/Promethyxx) |

### Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

Oxytools_full connects to [TMDB](https://www.themoviedb.org/privacy-policy) and [Fanart.tv](https://fanart.tv) only when the user uses the Scraper. Oxytools_Office has no network connectivity.

---

## License

This project is licensed under the GNU General Public License v3.0 — see Licenses.md for details.

---

# Roadmap

## 🟢 IN PROGRESS
- feat:
  - Visual Workflow
  - Delete shell confirmation and traduce dynamically
  - Best shell integration with new shell menu
  - Tag management, complete custom field, add field
- fix:
  - pdf merge
## 🟡 NEXT
- WinGet release
## 🔵 LATER
- ci:
  - Automate WinGet updates through CI pull requests
---
