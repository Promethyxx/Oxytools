# Roadmap

## 🟢 IN PROGRESS
- MS Store release
- WinGet release

## 🟡 NEXT
### chore:
- Investigate mkvmerge for MKV only
- Investigate an Android version for pro version
### feat:
- Better shell integration with the new shell menu
- Doc format pmd to pdf
- Tag management: complete custom fields, add field
- Rename from scraped metadata: templates, preview, undo, Jellyfin/Plex/Kodi presets
- Batch track management without remux: default/forced flags, languages, track names
- Library health check: missing NFO/poster/episodes, duplicates, inconsistent names, untagged languages
- Scraper: AniList/AniDB for anime, manual pick on multiple results, multi-language metadata, collection.nfo

## 🔵 LATER
### feat:
- Chapters: edit, import/export, auto-generate by interval
- Persistent conversion queue: pause/resume, parallel jobs, size and time estimate, crash recovery
- Hardware encoders (NVENC, QSV, VAAPI) and HEVC/AV1 presets with HDR and all-track preservation
- Audio normalization (loudnorm) and file integrity check
- Media info panel (ffprobe) with CSV report export
- CLI mode (`oxytools tag ...`)
- Linux file manager context menu (KDE Dolphin service menu)
- Subtitles: extract, convert SRT/ASS, timing shift
### ci:
- Automate WinGet, MS Store updates through CI
### chore:
- Add languages: Arabic, Egyptian Arabic, Iranian Persian, Urdu
---
