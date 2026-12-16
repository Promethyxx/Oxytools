<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/oxytools_dark.png">
    <img src="assets/oxytools_light.png" alt="Oxytools" width="320">
  </picture>
</p>

<h3 align="center">Rust portable GUI toolkit for conversion, renaming, tagging and scraping</h3>

<p align="center">
  <a href="https://github.com/Promethyxx/Oxytools/releases"><img src="https://img.shields.io/github/v/release/Promethyxx/Oxytools" alt="Release"></a>
  <a href="https://github.com/Promethyxx/Oxytools/releases"><img src="https://img.shields.io/github/downloads/Promethyxx/Oxytools/total" alt="Downloads"></a>
  <a href="LICENSE.MD"><img src="https://img.shields.io/badge/license-GPL--3.0-blue.svg" alt="License"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-2024%20edition-orange.svg" alt="Rust"></a>
</p>

Oxytools is a Rust portable GUI toolkit that brings together a collection of tools such as conversion, renaming, tagging, and scraping, with bundled binaries (ffmpeg, ffprobe, mkvpropedit).

Oxytools_Pro is a restricted version of Oxytools with fewer modules, and does not include an API or network connectivity. It is designed for professional use.

- **Platforms:** `Linux x64` · `Windows x64`
- **Languages:** Amharic · Bengali · Dutch · English · French · German · Hausa · Hindi · Indonesian · Italian · Japanese · Korean · Mandarin · Marathi · Nigerian Pidgin · Polish · Portuguese · Russian · Spanish · Swahili · Tagalog · Tamil · Telugu · Thai · Turkish · Ukrainian · Vietnamese

Build: [BUILD.md](BUILD.md) · Privacy: [PRIVACY.md](PRIVACY.md)

## Screenshots

<p align="center">
  <img src="assets/screenshots/oxytools_dark_1.png" alt="File renamer, dark theme" width="49%">
</p>
<p align="center">
  <img src="assets/screenshots/oxytools_light_1.png" alt="Picture conversion, light theme" width="49%">
</p>

## Modules and key differences

| Differences | Oxytools | Oxytools_Pro |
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

## Quick Start

1. Download the latest release from [Releases](https://github.com/Promethyxx/Oxytools/releases)
2. Run it:
   - Windows: run the `.exe` - no installation needed
   - Linux: install the Flatpak with `flatpak install --user Oxytools_Lin_x64.flatpak`, then run `flatpak run io.github.Promethyxx.OxytoolsFull` (`OxytoolsPro` for Oxytools_Pro)
3. Drop your files or browse to select them
4. Choose your output format
5. Click "Execute"

---
# Roadmap

## 🟢 IN PROGRESS
- MS Store release
- WinGet release
### feat:
- Visual Workflow
- Better shell integration with the new shell menu
- Tag management: complete custom fields, add field
### fix:
- PDF merge
### chore:
- Add right-to-left languages: Arabic, Egyptian Arabic, Iranian Persian, Urdu
## 🟡 NEXT
### chore:
- Investigate mkvmerge for MKV only
- Investigate an Android version
## 🔵 LATER
### ci:
- Automate WinGet, MS Store updates through CI
---
