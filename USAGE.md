# Using Oxytools

Oxytools_Core does not include the Audio, Video, Tag and Scrapper tabs, has no internet access and ships without bundled binaries.

## Basics

1. Drop files onto the window, or use **Browse**.
2. Pick a tab, choose an action and its options.
3. Run it with **RUN ALL**.

Conversions write their result next to the original, usually with `_oxytools` in the name. When two files of a folder share a name (`photo.jpg` and `photo.png`), the second result carries the extension (`photo_png`). A conversion never overwrites an existing file: it adds a number to the name (`report_oxytools_2.pdf`). Renaming and tagging change the files themselves, so keep a copy of anything you cannot recreate.

When files fail, they are listed under the progress bar (hover a name to see why) and the list can be saved as a text report.

The tutorial can be reopened at any time from the settings.

## Tabs

| Tab | What it does |
|---|---|
| Archive | Compress, extract, test and convert archives, back up a folder, or compress each subfolder separately |
| Audio | Convert audio files, change the volume from 1 to 500 % (while converting, or keeping the format), or extract the audio track of a video without re-encoding |
| Doc | Convert documents, and compress, crop, merge, split, rotate, number, reorder, protect, unlock, repair, watermark, annotate or stamp PDF files |
| Picture | Convert, crop, resize, rotate, upscale, watermark, make memes and multi-size ICO files |
| Video | Convert or remux, trim, merge, add or extract subtitles, burn them in, make thumbnails |
| Rename | Find and replace, insert, delete, number, change case, clean up names and extensions |
| Tag | Write MKV tags and posters from NFO files, mark as watched, edit the title, custom fields, track flags, chapters, reset tags, undo |
| Scrapper | Fetch metadata and artwork for movies and series from TMDB and Fanart |
| Workflow | Chain actions and save them as presets |

## Integrity check

In the Audio and Video tabs, the **Check integrity** action decodes each file from start to end. A file fails when ffmpeg reports a decoding error or when it stops before the announced duration; failures are listed with the batch errors. Nothing is written or modified.

## Series renaming preview

In the Scrapper tab, with renaming ticked, **Preview renaming** under a series lists the new name of each episode before you choose it. Nothing is renamed.

## Media info

In the Audio, Video, Image and Document tabs, **Media info** describes the loaded files: streams, codecs and languages read by ffprobe for audio and video, dimensions and EXIF for pictures, pages and properties for documents. **Export as CSV** writes one line per file, separated by semicolons. Nothing is modified.

## Subtitles

**Convert / shift subtitles**, in the Video tab, takes SRT, ASS and VTT files. It changes their format, moves their timing by the offset in seconds (positive: later, negative: earlier), or both, and always writes UTF-8. Styles of an ASS file are kept when the format stays the same.

## Loudness

**Normalize loudness**, in the Audio tab (Convert and Volume) and the Video tab (Convert), brings files to the same perceived level: -16 LUFS, the usual level for streaming, or -23 LUFS, the EBU R128 level for broadcasting. It replaces the volume slider and reads each track once before writing it. In the Video tab the picture follows your settings and the audio tracks are re-encoded.

## Archives

Tick **One archive for all items** to put everything loaded into a single archive, named after the folder of the first item.

Folders and files can be packed as `zip`, `7z`, `tar`, `tar.gz`, `tar.bz2`, `tar.xz`, `rar`, `tar.lz4` or `tar.zst`. A `rar` is written in the RAR 5 format; `zip`, `7z` and `rar` can be protected by a password.

`gz`, `bz2`, `xz`, `lz4` and `zst` hold a single file and are offered only when no folder is selected. The compression level applies to every format but `tar`. For `zst`, the default position is the usual zstd level 3 and 9 is its level 19, much slower. For `lz4`, positions 7 to 9 use the high compression mode.

`zip`, `7z` and `rar` archives can be protected with a password (AES-256), which is never saved. Fill the same field to extract or convert a protected archive.

When extracting, **Show contents** lists the files of the first archive loaded so that only the ticked ones are extracted.

An archive can be cut into volumes by giving their size. A `zip` gets the usual `name.z01`, `name.z02`... `name.zip`: load the `.zip` to read it back. Other formats get `name.7z.001`, `name.7z.002`...: load the `.001`. A `rar` makes its own volumes, `name.part1.rar`, `name.part2.rar`...: split RAR archives are read from their first volume.

While an archive job or a backup runs, a bar shows the bytes handled, with a button to cancel: what was half written is removed.

**Modify** changes an archive without unpacking it: show its contents, untick what to remove, add files or folders (they go to the root and replace those of the same name), then run. The archive itself is rewritten, and only replaced once the new one has been checked, so a failure or a cancellation leaves it as it was. It works for `zip`, `7z`, `rar` and `tar` archives. A split `rar` is written again as RAR 5, and a `rar` using settings that cannot be kept is refused.

An archive operation never overwrites an existing file or folder: it adds a number to the name (`photos_2.zip`). Symbolic links found inside a folder are not followed. Backups are named `Backup_YYYYMMDD_HHMMSS.zip` and never include themselves.

## PDF pages

Pages are given as a list of numbers such as `1,3,5`; an empty field means every page. Anything else is reported as an error and nothing is changed.

## Renaming

The list shows the original and the new name before anything is changed. **Apply** renames the files and **Undo** restores the previous names. Sets of rules can be saved and loaded again.

## Tagging and scraping

The Scrapper needs your own TMDB API key, and a Fanart key for the extra artwork. "Save keys" puts them in the credential store of your system (Windows Credential Manager, Secret Service or KWallet on Linux, Keychain on macOS). An existing `.env` file can still be loaded; once the keys are saved, delete it.

Metadata and artwork are saved next to the media files or in an `Extras/` subfolder, where the Tag tab looks for them. Titles and summaries are requested in the language of the application. Tagging a folder leaves the videos of its `Extras/` subfolders untouched.

## Editing MKV files in place

The Tag tab changes MKV files without remuxing them.

- **Custom fields**: read the global tags of the first file, then edit or add fields. They are written to every selected file; an empty value removes a field, and fields not listed are kept.
- **Tracks**: pick a track by type and number (audio 2, for example) and set its default and forced flags, language and name on every selected file. Making a track the default removes the flag from the other tracks of its type. A name of `-` removes the name.
- **Chapters**: load them from the first file or from a text file, edit and apply them, generate one every few minutes, export them next to each file, or remove them. Chapters are handled in the simple `CHAPTER01=` format: nested chapters and names in several languages are not kept.
- **Undo last change**: before each write, the title, global tags, track properties, chapters and cover pictures are saved in `tag_backups` in the config folder. Only the last state of a file is kept, and it is lost if the file is renamed or moved.

## Library health check

In the Scrapper tab, drop one or more folders and use **Check library**. It reports videos without an NFO or a poster, gaps in episode numbering, duplicates, names that differ from the rest of their folder, and audio or subtitle tracks without a language. `Extras/` folders are ignored, nothing is changed, and the report can be exported as CSV.

## Sources and languages

- **Anime (AniList)** searches AniList instead of TMDB. It needs no key, but gives no cast, seasons or episode titles. Workflows and the folder queue keep using TMDB.
- **Metadata language** sets the language of TMDB titles and summaries. A summary missing in that language is filled in English.
- A movie that belongs to a TMDB collection gets the set in its NFO, and a `collection.nfo` next to it.

## Renaming from scraped metadata

In the Scrapper tab, tick **Rename the file** to name a movie after the chosen result, with its year as `Title (2021)` if **Add the year** is ticked. Subtitles, NFO and images of the movie are renamed with it, an existing file is never overwritten, and the undo button restores the previous names. Episodes of a series are renamed `Show 01x02 - (Episode name)`, or `Show 01x02` when **Episode titles** is unticked; the season and episode numbers are read from the file name.

Under **Rename the file**, at most one box can be ticked; with none, names are as above. **01x01** or **S01E01** picks the numbering. **Jellyfin**, **Kodi** and **Plex** follow the naming of that server and always add the year; Jellyfin and Plex also put the TMDB ID in movie names. Files are renamed where they are: no folder is created.

**Queue movies** goes through the loaded files or folder one movie at a time. A single exact match is applied on its own; otherwise you choose, search again, skip or stop. `Extras/` folders are left out.

## Workflows

1. In the Workflow tab, choose the tab of step 1: it opens so you can pick the operation and its options, then confirm. **➕** adds the next step.
2. Click **⚙** to change a step.
3. Name the workflow and save it to reuse it later.
4. Drop files and click **Run workflow**.

## Explorer context menu (Windows)

**Settings → Explorer context menu** adds Oxytools to the right-click menu of `.mkv` files and folders. Update the entries after moving the executable. Its tag actions can be reverted with **Undo last change** in the Tag tab, like those of the application. The Microsoft Store version adds the menu automatically when installed, so it has no such setting.

## Updates

At startup, Oxytools asks GitHub for the latest release. When there is a newer one, it offers to update: **Yes** downloads it, checks it against the published SHA-256, replaces the app and restarts it. This works for the Windows executable, the macOS app (copied to a folder you can write to, such as Applications) and the Flatpak. The Microsoft Store package is updated by the Store; Oxytools_Core and Android do not check. The check can be turned off in the Settings tab.

A Flatpak installed before 1.29.0 has to be updated by hand once, to receive the permission that lets it install updates.

## Dolphin context menu (Linux)

In the Settings tab, **Add to context menu** writes a KDE service menu in `~/.local/share/kio/servicemenus`, with the same actions as the Windows menu, for `.mkv` files and folders.

## Queue

**Add to queue** keeps the files of the tab with their current settings; **Start the queue** runs the waiting batches one after the other. **Pause** lets the files in progress end and starts no other one. During a batch, the time left and the output size are estimated from the files already done. The number of files processed at once is set in the Settings tab.

The queue is saved in `queue.toml` in the config folder, batches started with **Run all** included. After a crash or after closing the app, the unprocessed files are listed again: an interrupted file starts over, and its partial output is removed. Workflows are not saved, nor are batches that need a password, a selection inside an archive, or an archive modification.

## Settings and logs

Theme, language, number of parallel jobs and config folder are in the Settings tab. Changing the config folder requires a restart.

A settings or workflow file that can no longer be read is kept next to the new one with `.bad` added to its name, so that its content can be recovered.

By default, settings and the log file are kept in an `oxytools_config` folder next to the application. If that location is read-only, they go to your user folder. The log can be opened from the settings and is useful when reporting a bug. Above 5 MB it is renamed `oxytools.log.old` and a new one is started.

The bundled tools (ffmpeg, ffprobe, mkvmerge, mkvpropedit) are extracted once per version and checked at each launch. They take about 400 MB in an `oxytools_tools` folder: in the temporary folder on Windows, in the cache of your user on Linux and macOS. It can be deleted when Oxytools is closed; the tools of an older version are removed on their own.

See also: [PRIVACY.md](PRIVACY.md) · [Report a problem](https://github.com/Promethyxx/Oxytools/issues)

## Verifying a download

Release files carry a build provenance attestation. With the GitHub CLI:

```
gh attestation verify <file> --repo Promethyxx/Oxytools
```
