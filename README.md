<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/oxytools_dark.png">
    <img src="assets/oxytools_light.png" alt="Oxytools" width="320">
  </picture>
</p>

<h3 align="center">Rust portable GUI toolkit for conversion, renaming, tagging and scraping</h3>

<p align="center">
  <a href="https://github.com/Promethyxx/Oxytools/actions/workflows/oxytools_cicd.yml"><img src="https://github.com/Promethyxx/Oxytools/actions/workflows/oxytools_cicd.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/Promethyxx/Oxytools/actions/workflows/oxytools_fuzz.yml"><img src="https://github.com/Promethyxx/Oxytools/actions/workflows/oxytools_fuzz.yml/badge.svg" alt="Fuzz"></a>
  <a href="https://github.com/Promethyxx/Oxytools/actions/workflows/oxytools_coverage_and_scorecard.yml"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FPromethyxx%2FOxytools%2Fbadges%2Fcoverage.json" alt="Coverage"></a>
  <a href="https://www.bestpractices.dev/projects/18475"><img src="https://www.bestpractices.dev/projects/18475/badge" alt="OpenSSF Best Practices"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/Promethyxx/Oxytools"><img src="https://api.scorecard.dev/projects/github.com/Promethyxx/Oxytools/badge" alt="OpenSSF Scorecard"></a>
</p>

<p align="center">
  <a href="https://github.com/Promethyxx/Oxytools/releases"><img src="https://img.shields.io/github/v/release/Promethyxx/Oxytools" alt="Release"></a>
  <a href="https://github.com/Promethyxx/Oxytools/releases"><img src="https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS%20%7C%20Android-lightgrey" alt="Platforms"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2FPromethyxx%2FOxytools%2FHEAD%2FCargo.toml&query=%24.package%5B%27rust-version%27%5D&suffix=%2B&label=rust&color=orange" alt="Rust"></a>
  <a href="LICENSE.MD"><img src="https://img.shields.io/badge/license-GPL--3.0-blue.svg" alt="License"></a>
</p>

<p align="center">
  <a href="https://github.com/Promethyxx/Oxytools/issues"><img src="https://img.shields.io/badge/testers-wanted-brightgreen" alt="Testers wanted"></a>
</p>

<details>
<summary><b>Languages</b> (28)</summary>
<br>
<table align="center">
  <tr>
    <td align="center">English</td>
    <td align="center">Français</td>
    <td align="center">Deutsch</td>
    <td align="center">Español</td>
    <td align="center">Italiano</td>
  </tr>
  <tr>
    <td align="center">Nederlands</td>
    <td align="center">Polski</td>
    <td align="center">Português</td>
    <td align="center">Türkçe</td>
    <td align="center">Русский</td>
  </tr>
  <tr>
    <td align="center">Українська</td>
    <td align="center">中文</td>
    <td align="center">日本語</td>
    <td align="center">한국어</td>
    <td align="center">ไทย</td>
  </tr>
  <tr>
    <td align="center">Tiếng Việt</td>
    <td align="center">Bahasa Indonesia</td>
    <td align="center">Tagalog</td>
    <td align="center">हिन्दी</td>
    <td align="center">বাংলা</td>
  </tr>
  <tr>
    <td align="center">मराठी</td>
    <td align="center">தமிழ்</td>
    <td align="center">తెలుగు</td>
    <td align="center">አማርኛ</td>
    <td align="center">Hausa</td>
  </tr>
  <tr>
    <td align="center">Kiswahili</td>
    <td align="center">Naijá</td>
    <td align="center">Slovenščina</td>
  </tr>
</table>
</details>

Oxytools is a Rust portable GUI toolkit that brings together a collection of tools such as conversion, renaming, tagging, and scraping, with bundled binaries (ffmpeg, ffprobe, mkvmerge, mkvpropedit).

Oxytools_Core is a restricted version of Oxytools with fewer modules, and does not include an API or network connectivity. It is designed for professional use.

Roadmap: [ROADMAP.MD](ROADMAP.MD)

Usage: [USAGE.md](USAGE.md) · Build: [BUILD.md](BUILD.md) · Privacy: [PRIVACY.md](PRIVACY.md)

## Screenshots

<p align="center">
  <img src="assets/screenshots/Oxytools_en_1.png" alt="File renamer, dark theme" width="49%">
</p>
<p align="center">
  <img src="assets/screenshots/Oxytools_en_2.png" alt="Picture conversion, light theme" width="49%">
</p>
<p align="center">
  <img src="assets/screenshots/Oxytools_en_3.png" alt="MKV tagging, dark theme" width="49%">
</p>

## Modules and key differences

| Differences | Oxytools | Oxytools_Core |
|--------|:-----:|:----------:|
| Archives (7Z, ZIP, TAR, gz, bz2, xz, lz4, zstd, RAR) | ✅ | ✅ |
| Audio (AAC, FLAC, MP3, OGG) | ✅ | ❌ |
| Documents (DOCX, HTML, MD, LaTeX, ODT, PDF...) | ✅ | ✅ |
| File renamer (case, find, insert, numbering, replace...) | ✅ | ✅ |
| Pictures (JPG, JXL, PNG, WebP…) | ✅ | ✅ |
| Scraper (Fanart, TMDB) | ✅ | ❌ |
| Tagger (MKV tagging) | ✅ | ❌ |
| Video (mkv, mp4, webm) | ✅ | ❌ |
| Visual workflow (chained actions, saved presets) | ✅ | ✅ |
| Bundled binaries (ffmpeg, ffprobe, mkvmerge, mkvpropedit) | ✅ | ❌ |
| Internet access | ✅ | ❌ |

## Quick Start

1. Download the latest release from [Releases](https://github.com/Promethyxx/Oxytools/releases)

   On Windows, Oxytools is also on the Microsoft Store: `winget install Oxytools --source msstore`. Only the full version is available through winget and the Microsoft Store for now, not Oxytools_Core.

   On Windows, Oxytools can also be installed with [Scoop](https://scoop.sh):

   ```powershell
   scoop bucket add promethyxx https://github.com/Promethyxx/scoop-bucket
   scoop install promethyxx/oxytools
   ```

2. Run it:
   - Windows: run the `.exe` - no installation needed
   - Linux: install the Flatpak with `flatpak install --user Oxytools_Lin_x64.flatpak`, then run `flatpak run io.github.Promethyxx.OxytoolsFull` (`OxytoolsCore` for Oxytools_Core)
   - Android: install the Oxytools_Core `.apk` (Oxytools_Core only)
3. Drop your files or browse to select them
4. Choose your output format
5. Click "Execute"

---
