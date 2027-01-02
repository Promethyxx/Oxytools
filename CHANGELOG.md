## [1.33.0] - 2027-01-02

### 🚀 Features

- *(scrap)* Keep the API keys in the system credential store

### 🐛 Bug Fixes

- *(pic)* Keep the JXL pivot in memory to avoid name collisions
- *(mkv)* Replace the snapshot only once the new one is complete
- *(scrap)* Never save an HTTP error page as a series image
- *(rename)* Keep the spaces and # of saved replace rules
- *(scrap)* Report the NFO files that cannot be written
- *(library)* Keep formulas as text in the CSV export
- *(queue)* Set an unreadable queue aside instead of overwriting it
- *(files)* Do not follow links that loop back to a parent folder
- *(binaries)* Log when a system binary replaces a bundled one
- *(doc)* Limit the size of the parts read from office documents
- *(pic)* Write the JXL files atomically
- *(scrap)* Encode the Fanart key as a query parameter
- *(files)* Never overwrite a file when testing that a folder is writable
- *(files)* Keep temporary files in a private folder
- *(doc)* Sanitize the HTML made from Markdown
- *(scrap)* Require https for pictures and cap the size of the answers
- *(doc)* Limit the size of unpacked PDF streams
- *(archive)* Refuse decompression bombs

### ⚙️ Miscellaneous Tasks

- Build with the locked dependencies
- Pin the versions of the cargo tools

### 💼 Other

- Make dotenvy part of the full feature
## [1.32.1] - 2027-01-01

### 🐛 Bug Fixes

- *(doc)* Never overwrite or delete an existing file
- *(settings)* Write settings in one go and keep unreadable ones
- *(shell)* Save MKV files before tagging them from the context menu
- *(tag)* Change tags and run workflow backups without freezing the window

### ⚡ Performance

- *(tools)* Extract the bundled tools once, without delaying the window
## [1.32.0] - 2027-01-01

### 🚜 Refactor

- Group the batch state behind a single lock
- Split the application state into one struct per tab
- Return the failure reason from archive, picture and document operations
- Use enums for the tab actions, sections and modes
## [1.31.0] - 2026-12-30

### 🚀 Features

- Keep a conversion queue with pause, resume and estimates
## [1.30.0] - 2026-12-30

### 🚀 Features

- *(linux)* Add a Dolphin service menu
## [1.29.0] - 2026-12-30

### 🚀 Features

- Update the app from GitHub releases
## [1.28.0] - 2026-12-30

### 🚀 Features

- *(scraper)* Check the library, search AniList and choose the metadata language
## [1.27.0] - 2026-12-30

### 🚀 Features

- *(tag)* Edit custom fields, tracks and chapters, with undo
## [1.26.0] - 2026-12-30

### 🚀 Features

- Check video integrity and attest release files
## [1.25.0] - 2026-12-30

### 🚀 Features

- *(scraper)* Add numbering styles and Jellyfin, Kodi and Plex naming presets
- *(video)* Add VAAPI hardware encoding on Linux
- *(audio)* Add two-pass loudness normalization with -16 and -23 LUFS targets
- *(video)* Convert SRT, ASS and VTT subtitles and shift their timing
- Add a media info window to the audio, document, image and video tabs
- *(scraper)* Preview series renaming before choosing a result
- *(audio)* Add an integrity check action

### 📚 Documentation

- Update the roadmap
## [1.24.0] - 2026-12-29

### 🚀 Features

- Add audio volume control and sort menus in the alphabet of the language
## [1.23.0] - 2026-12-29

### 🐛 Bug Fixes

- *(scraper)* Rename series episodes, with an option to keep their titles
## [1.22.1] - 2026-12-29

### 🚜 Refactor

- Split source files over 1000 lines into modules
## [1.22.0] - 2026-12-28

### 🐛 Bug Fixes

- *(scraper)* Remember the keys file loaded from outside the config folder

### 📚 Documentation

- Add macOS to the platforms badge
## [1.21.0] - 2026-12-28

### 🚀 Features

- *(image)* Add HEIC input, lossy WebP, WebP and PNG animations, and keep colour profiles
## [1.20.0] - 2026-12-28

### 🚀 Features

- *(image)* Show and remove EXIF metadata, keep it when editing, and apply the RAW orientation
## [1.19.3] - 2026-12-28

### 🐛 Bug Fixes

- *(image)* Fix output formats, orientation, transparency, overwriting and other image bugs

### 🧪 Testing

- *(scrap)* Cover the workflow scrape step
## [1.19.2] - 2026-12-28

### 🐛 Bug Fixes

- *(fuzz)* Restore the convert target build
## [1.19.1] - 2026-12-28

### 🐛 Bug Fixes

- *(media)* Keep embedded covers, mux languages and every text subtitle, and never overwrite results
## [1.19.0] - 2026-12-28

### 🐛 Bug Fixes

- *(media)* Repair audio and video conversions and let them be cancelled
## [1.18.0] - 2026-12-28

### 🚀 Features

- *(doc)* Keep lists, images, styles and page layout across conversions
## [1.17.0] - 2026-12-28

### 🚀 Features

- *(doc)* Keep formatting when converting DOCX and ODT

### 🐛 Bug Fixes

- *(doc)* Respect page rotation and keep existing annotations
- *(lang)* Call the PDF stamp a stamp in every language
## [1.16.1] - 2026-12-28

### 🐛 Bug Fixes

- *(doc)* Decode named and numeric HTML entities
## [1.16.0] - 2026-12-28

### 🚀 Features

- *(scrap)* Rename movies from scraped metadata and queue them
- *(archive)* Pack several items into one archive
- *(archive)* Protect and open zip and 7z archives with a password
- *(archive)* Extract zip entries using deflate64, bzip2, lzma, xz, ppmd and zstd
- *(archive)* List the contents and extract selected files
- *(archive)* Test the integrity of an archive
- *(archive)* Apply the compression level to 7z archives
- *(archive)* Extract, list and test RAR archives
- *(archive)* Split archives into volumes and read split sets
- *(archive)* Show byte progress and allow cancelling
- *(archive)* Apply real compression levels to zstd and lz4
- *(archive)* Add and remove files in an existing archive
- *(archive)* Modify the archive itself
- *(archive)* Run the backup in the background with progress
- *(archive)* Create and read split zip volumes (.z01)
- *(archive)* Create and modify rar archives

### 🐛 Bug Fixes

- *(archive)* Import Arc in the Pro build
- *(fuzz)* Restore names target build after movie renaming
- *(doc)* Keep content lost in document conversions

### 🧪 Testing

- *(archive)* Use data that shows the effect of the 7z level

### ⚙️ Miscellaneous Tasks

- *(deny)* Ignore RUSTSEC-2026-0724 until accesskit moves to zbus 6
## [1.15.0] - 2026-12-27

### 🚀 Features

- *(archive)* Add gz, bz2, xz, lz4, zst and tar.* formats, fix tar extraction

### 🐛 Bug Fixes

- *(tag)* Keep existing tags when marking a file as watched
- *(scrap)* Strip request URLs from errors so API keys are not exposed
- *(archive)* Support zip entries over 4 GB and stop following symbolic links
- *(doc)* Reject invalid PDF page lists instead of processing every page
- *(archive)* Never overwrite an existing archive or folder
- *(archive)* Add the time to backup names so a backup never replaces another
- *(archive)* Keep backups out of the backup being written
- *(rename)* Refuse new names that would move a file out of its folder
- *(doc)* Merge PDFs once instead of once per file
- *(binaries)* Keep the extracted tools of another running instance
- *(pro)* Remove reqwest and network permissions from the Pro version
- *(scrap)* Report HTTP errors, follow the app language and fetch details in parallel
- *(tag)* Replace the cover instead of adding it again
- *(rename)* Show invalid regex rules instead of ignoring them
- *(tag)* Skip Extras folders in workflows like in the context menu
- *(log)* Rotate the log file above 5 MB
- *(tag)* Always write the rating with one decimal

### 📚 Documentation

- Document the archive formats, page lists and Android version

### 🚜 Refactor

- *(utils)* Read the ffprobe duration with serde_json

### ⚙️ Miscellaneous Tasks

- Verify the SHA-256 of downloaded binaries before building
- Pass the Android keystore and password without writing them in the checkout

## [1.14.1] - 2026-12-26

### ⚙️ Miscellaneous Tasks

- Delete previous runs after success in every workflow

## [1.14.0] - 2026-12-25

### 🚀 Features

- *(android)* Add entry point and shared storage access

### 🐛 Bug Fixes

- *(android)* Disable eframe accessibility with the native activity
- *(android)* Replace html2md with htmd
- *(fuzz)* Add the missing office2pdf dependency

### 🚜 Refactor

- *(ui)* Route file dialogs through a picker with an in-app explorer
- Move the application into a library crate

### ⚙️ Miscellaneous Tasks

- Merge Linux and Windows check workflows
- Rename Linux CI workflow to Flatpak
- Add macOS ARM64 workflow
- Rename Windows CI workflow to CI/CD
- Merge coverage and Scorecard workflows
- Run fuzz, coverage and Scorecard weekly
- Add Android APK workflow
- *(deny)* Remove unused advisory exceptions
- *(android)* Build the current branch when the release has no Android support

### 💼 Other

- *(android)* Add package metadata and oxytools profile

## [1.13.1] - 2026-12-24

### 🐛 Bug Fixes

- Give files sharing a name distinct outputs

## [1.13.0] - 2026-12-24

### 🚀 Features

- *(ui)* List failed files and save them as a text report

### 🐛 Bug Fixes

- *(image)* Detect the format from the content, not the extension

## [1.12.0] - 2026-12-24

### 🚀 Features

- *(workflow)* Open the tab of a step to choose its operation

## [1.11.0] - 2026-12-24

### 🚀 Features

- *(workflow)* Build numbered steps in the workflow tab

## [1.10.1] - 2026-12-23

### 🐛 Bug Fixes

- *(tag)* Write temporary tag files to the temp directory

### ⚙️ Miscellaneous Tasks

- Publish updates to the Microsoft Store
- Release 1.10.1

## [1.10.0] - 2026-12-23

### 🚀 Features

- *(doc)* Convert PPTX to PDF
- *(doc)* Convert PPTX to PDF

### 🐛 Bug Fixes

- *(doc)* Fail on unsupported conversions instead of copying the file
- *(msix)* Declare the context menu in the Store package

### 📚 Documentation

- Add roadmap link to README

### ⚙️ Miscellaneous Tasks

- Release 1.10.0
- *(deny)* Allow 0BSD and ignore quick-xml advisories from typst

## [1.9.2] - 2026-12-22

### 🐛 Bug Fixes

- *(rename)* Prevent overflow on extreme numbering and delete values
- Report a successful MKV tag reset despite mkvpropedit warnings
- *(rename)* Allow case-only renames on case-insensitive file systems

### 📚 Documentation

- Update README badges, languages and image paths
- Require tests for new functionality
- Add usage documentation
- State the GPL licence of the bundled FFmpeg build
- Add OpenSSF Best Practices badge

### 🧪 Testing

- Add on-demand fuzz targets for documents, names and renaming
- Cover interface, job queue, settings, MKV tags and scraper output
- Cover rename rules and the rename tab
- Cover image conversions, errors and the image tab
- Cover document conversions and PDF tools
- Cover every job action on good and broken files
- Cover workflows and tab controls
- Cover the tag and scraper tabs, archives, widgets and the main window

### ⚙️ Miscellaneous Tasks

- Add manual OpenSSF Scorecard workflow and badge
- Pin actions by SHA and limit write permissions
- Update deps
- Split checks and CI by platform
- Add test coverage and badge
- Exclude test files from coverage

## [1.9.1] - 2026-12-20

### 🚀 Features

- *(ui)* Sort languages by English name like Oxycash
- *(dev)* Add screenshots feature to capture every language
- *(dev)* Capture one screenshot per module and open the action menu
- *(ui)* Add the action row to the video tab
- *(ui)* Add a keep original quality option to archive, audio, image and video
- *(video)* Remux MKV with mkvmerge and keep all tracks with ffmpeg
- *(video)* Add quality control, resize, HDR tone-mapping, audio filter, trim, merge, mux, subtitles, thumbnail and command preview

### 🐛 Bug Fixes

- *(ui)* Silence the unused result in the video action menu
- *(lang)* Translate the new video strings in the 25 other languages

### 📚 Documentation

- Update ROADMAP
- Update ROADMAP
- *(readme)* Rename screenshots
- *(roadmap)* Drop the video items that are done

### ⚙️ Miscellaneous Tasks

- Add bundled tools to PATH before full tests
- Fix called checks workflow path
- Run checks on Windows only

## [1.7.0] - 2026-12-18

### 🚀 Features

- *(i18n)* Load translations from TOML files
- *(i18n)* Add 25 languages with embedded Noto fonts
- *(workflow)* Chain actions and save them as presets
- *(tutorial)* Add a first launch tutorial, reopenable from the settings
- *(tutorial)* Add a don't show again checkbox and move the button to the top of the settings
- *(workflow)* Record Tag actions as steps instead of running them
- *(workflow)* Record scraper steps and pick TMDB results at run time
- *(workflow)* Record every file module, including backup and multi-compress
- *(workflow)* Record rename rules as a workflow step
- *(doc)* Add optional image downsampling to PDF compression
- *(doc)* Protect PDFs with AES-256 (V5, R6)

### 🐛 Bug Fixes

- Remove panicking unwraps
- *(shellext)* Build again with the TOML translations
- *(i18n)* Translate the interface strings left in English
- *(rename)* Leave the cleaning options unchecked by default
- *(archive)* Write converted archives next to the source file
- *(doc)* Wrap text by Helvetica metrics and stop panicking on accented words
- *(doc)* Rebuild split and merge on a correct page-tree copy
- *(doc)* Use unique temp file names for intermediate PDFs
- *(doc)* Isolate overlays from page content and honor rotation and crop box
- *(doc)* Encode watermark and annotation text correctly
- *(doc)* Keep extracting PDF text when a page fails
- *(ui)* Label the PDF signature feature as a stamp

### 📚 Documentation

- *(changelog)* Restore the 1.2.0 section
- Extract roadmap from README and add ROADMAP.MD
- Update ROADMAP
- Update ROADMAP
- Update ROADMAP

### 🚜 Refactor

- *(ui)* Split ui.rs into one module per tab

### 🎨 Styling

- *(doc)* Apply rustfmt and fix clippy byte_char_slices

### 🧪 Testing

- Isolate output directory per test and run in parallel
- *(doc)* Add PDF regression tests for text, split, merge, protect and overlays

### ⚙️ Miscellaneous Tasks

- Update auto to manual
- Replace wrong name

### 💼 Other

- Raise the minimum Rust version to 1.100
- Add getrandom to Cargo.lock
- Add getrandom to Cargo.lock

## [1.1.0] - 2026-12-14

### 🚀 Features

- Remember window position and open maximized

### 🐛 Bug Fixes

- *(tag)* Pass paths as OsStr instead of to_str().unwrap()
- Make Pro build clippy-clean, unyank owned_ttf_parser

### 📚 Documentation

- Update README
- Update README

### ⚙️ Miscellaneous Tasks

- Run workflows on push and pull_request, unify action versions
- Keep release workflow manual
- Bump version to 1.1.0

## [1.0.1] - 2026-12-12

### 📚 Documentation

- Update README

### ⚙️ Miscellaneous Tasks

- Bump version to 1.0.1

## [1.0.0] - 2026-12-11

### 🐛 Bug Fixes

- *(pic)* Adapt to resvg 0.51 font resolver API

### 📚 Documentation

- Add privacy policy
- Update README and add BUILD.md
- Update README
- Update README
- Add screenshots and badges to README
- Update screenshots and README

### ⚙️ Miscellaneous Tasks

- Delete signpath
- Deletion of signpath
- Update deps
- Update gitignore

## [0.2.5] - 2026-12-06

### 🚀 Features

- Windows shell integration and dynamic traduce

### 📚 Documentation

- README
- Update README
- Update README
- Update README
- Update changelog

### ⚙️ Miscellaneous Tasks

- Replace logo with transparent round version
- Editing comments
- Gitignore
- Prepare signpath and update shell

### 💼 Other

- Update deps and code for jiff 1

## [0.2.3] - 2026-11-28

### ⚙️ Miscellaneous Tasks

- Update title release
- Title in windows deletion

## [0.2.3] - 2026-11-28

### 📚 Documentation

- Update README roadmap
- Update README roadmap
- Rename CONTRIBUTING
- Update README roadmap
- Update SECURITY.md
- Update README roadmap
- Update README roadmap

### ⚙️ Miscellaneous Tasks

- Update dependancies
- Replace winres with winresource
- Add git-cliff config
- Replace chrono for jiff
- Update title

## [3.0.4] - 2026-05-24

### 🐛 Bug Fixes

- Normalize test filenames to lowercase
- Normalize test filenames to lowercase

## [Assets_Windows_x64] - 2026-04-02
