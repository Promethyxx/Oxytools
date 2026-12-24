# Using Oxytools

Oxytools_Pro does not include the Audio, Video, Tag and Scrapper tabs, has no internet access and ships without bundled binaries.

## Basics

1. Drop files onto the window, or use **Browse**.
2. Pick a tab, choose an action and its options.
3. Run it with **RUN ALL**.

Conversions write their result next to the original, usually with `_oxytools` in the name. When two files of a folder share a name (`photo.jpg` and `photo.png`), the second result carries the extension (`photo_png`). Renaming and tagging change the files themselves, so keep a copy of anything you cannot recreate.

When files fail, they are listed under the progress bar (hover a name to see why) and the list can be saved as a text report.

The tutorial can be reopened at any time from the settings.

## Tabs

| Tab | What it does |
|---|---|
| Archive | Compress, extract and convert archives (7Z, TAR, ZIP), back up a folder, or compress each subfolder separately |
| Audio | Convert audio files, or extract the audio track of a video without re-encoding |
| Doc | Convert documents, and compress, crop, merge, split, rotate, number, reorder, protect, unlock, repair, watermark, annotate or stamp PDF files |
| Picture | Convert, crop, resize, rotate, upscale, watermark, make memes and multi-size ICO files |
| Video | Convert or remux, trim, merge, add or extract subtitles, burn them in, make thumbnails |
| Rename | Find and replace, insert, delete, number, change case, clean up names and extensions |
| Tag | Write MKV tags and posters from NFO files, mark as watched, edit the title, reset tags |
| Scrapper | Fetch metadata and artwork for movies and series from TMDB and Fanart |
| Workflow | Chain actions and save them as presets |

## Renaming

The list shows the original and the new name before anything is changed. **Apply** renames the files and **Undo** restores the previous names. Sets of rules can be saved and loaded again.

## Tagging and scraping

The Scrapper needs your own TMDB API key, and a Fanart key for the extra artwork. They are stored locally in a `.env` file whose location you can change.

Metadata and artwork are saved next to the media files or in an `Extras/` subfolder, where the Tag tab looks for them.

## Workflows

1. In the Workflow tab, choose the tab of step 1: it opens so you can pick the operation and its options, then confirm. **➕** adds the next step.
2. Click **⚙** to change a step.
3. Name the workflow and save it to reuse it later.
4. Drop files and click **Run workflow**.

## Explorer context menu (Windows)

**Settings → Explorer context menu** adds Oxytools to the right-click menu of `.mkv` files and folders. Update the entries after moving the executable. The Microsoft Store version adds the menu automatically when installed, so it has no such setting.

## Settings and logs

Theme, language, number of parallel jobs and config folder are in the Settings tab. Changing the config folder requires a restart.

By default, settings and the log file are kept in an `oxytools_config` folder next to the application. If that location is read-only, they go to your user folder. The log can be opened from the settings and is useful when reporting a bug.

See also: [PRIVACY.md](PRIVACY.md) · [Report a problem](https://github.com/Promethyxx/Oxytools/issues)
