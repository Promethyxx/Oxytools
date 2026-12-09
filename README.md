![Oxytools Logo](assets/oxytools_dark.png)

[![License](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE.MD)
[![Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](https://www.rust-lang.org/)

# Oxytools

Oxytools_full is a Rust portable GUI toolkit that brings together a collection of tools such as conversion, renaming, tagging, and scraping, with bundled binaries (ffmpeg, ffprobe, mkvpropedit).

Oxytools_Pro is a restricted version of Oxytools_full with fewer modules, and does not include an API or network connectivity. It is designed for professional use.

---
- **Platforms:** `Linux x64` · `Windows x64`
- **Languages:** English · French

---
Build: [BUILD.md](BUILD.md)
---

## Modules and key differences

| Differences | Oxytools_full | Oxytools_Pro |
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

## Quick Start

1. Download the latest release from [Releases](../../releases)
2. Run it:
   - Windows: run the `.exe` - no installation needed
   - Linux: install the Flatpak with `flatpak install --user Oxytools_full_Lin-x64.flatpak`, then run `flatpak run io.github.Promethyxx.OxytoolsFull` (`OxytoolsPro` for Oxytools_Pro)
3. Drop your files or browse to select them
4. Choose your output format
5. Click "Execute"

---

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

Oxytools_full connects to [TMDB](https://www.themoviedb.org/privacy-policy) and [Fanart.tv](https://fanart.tv) only when the user uses the Scraper. Oxytools_Pro has no network connectivity.

---

## License

This project is licensed under the GNU General Public License v3.0 — see [LICENSE.MD](LICENSE.MD) for details.

---

# Roadmap

## 🟢 IN PROGRESS
- WinGet release
### feat:
- Visual Workflow
- Delete shell confirmation and translate dynamically
- Better shell integration with the new shell menu
- Tag management: complete custom fields, add field
### fix:
- PDF merge
### chore:
- Add languages: Portuguese, Spanish, German, Dutch, Italian, Arabic, Turkish, Mandarin, Korean, Russian, Japanese, Hindi, Polish, Ukrainian
## 🟡 NEXT
### chore:
- Investigate mkvmerge for MKV only
- MS Store release
## 🔵 LATER
### ci:
- Automate WinGet, MS Store updates through CI
---
