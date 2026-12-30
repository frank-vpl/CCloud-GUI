<p align="center">
  <img src="assets/logo.png" alt="CCloud GUI" width="120" />
</p>

<h1 align="center">CCloud GUI</h1>

<p align="center">
  <strong>A fast, native desktop client for browsing, streaming, and downloading movies and series.</strong><br/>
  Built with Rust for Windows, Linux, and macOS, with a full Persian right-to-left interface and an integrated libmpv player.
</p>

<p align="center">
  <a href="https://github.com/frank-vpl/CCloud-GUI/releases/latest"><img src="https://img.shields.io/github/v/release/frank-vpl/CCloud-GUI?style=for-the-badge&logo=github&label=Latest%20Release&color=E5112A" alt="Latest release" /></a>
  <a href="https://github.com/frank-vpl/CCloud-GUI/releases"><img src="https://img.shields.io/github/downloads/frank-vpl/CCloud-GUI/total?style=for-the-badge&logo=github&label=Total%20Downloads&color=1F883D" alt="Total downloads across all releases" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-3DA639?style=for-the-badge&logo=opensourceinitiative&logoColor=white" alt="MIT License" /></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10 / 11 x64" />
  <img src="https://img.shields.io/badge/Linux-Debian%2012%2B%20%7C%20Ubuntu%2022.04%2B-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Linux: Debian 12+ and Ubuntu 22.04+" />
  <img src="https://img.shields.io/badge/macOS-Intel%20%2B%20Apple%20Silicon-000000?style=for-the-badge&logo=apple&logoColor=white" alt="macOS Intel and Apple Silicon" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/egui%20%2F%20eframe-0.31-4B8BBE?style=for-the-badge" alt="egui / eframe 0.31" />
  <img src="https://img.shields.io/badge/libmpv-Integrated%20Player-6C3483?style=for-the-badge" alt="Integrated libmpv player" />
  <img src="https://img.shields.io/badge/Persian%20RTL-Full%20Interface-239F40?style=for-the-badge" alt="Full Persian RTL interface" />
</p>

<p align="center">
  <a href="https://github.com/frank-vpl/CCloud-GUI/releases"><strong>Download Latest Release</strong></a>
  &middot;
  <a href="#download-statistics"><strong>Live Download Stats</strong></a>
  &middot;
  <a href="#android-version"><strong>Android App</strong></a>
  &middot;
  <a href="#features"><strong>Features</strong></a>
  &middot;
  <a href="#tech-stack"><strong>Tech Stack</strong></a>
  &middot;
  <a href="#build-from-source"><strong>Build Guide</strong></a>
  &middot;
  <a href="#release-pipeline"><strong>Release Pipeline</strong></a>
</p>

<p align="center">
  <img src="docs/player.png" width="100%" alt="Full-screen CCloud playback with disappearing controls and a buffered seek bar" />
</p>

---

## Table of Contents

- [Table of Contents](#table-of-contents)
- [Overview](#overview)
- [Download Statistics](#download-statistics)
- [Download and Installation](#download-and-installation)
  - [Windows](#windows)
  - [Linux](#linux)
  - [macOS](#macos)
  - [Verify the checksum](#verify-the-checksum)
- [Android Version](#android-version)
- [Features](#features)
  - [Catalog and Discovery](#catalog-and-discovery)
  - [Series, Seasons, and Episodes](#series-seasons-and-episodes)
  - [Playback Engine](#playback-engine)
  - [Subtitles](#subtitles)
  - [Favorites, History, and Continue Watching](#favorites-history-and-continue-watching)
  - [Downloads and Resume](#downloads-and-resume)
  - [Interface and Localization](#interface-and-localization)
  - [In-App Updates](#in-app-updates)
- [Keyboard Shortcuts](#keyboard-shortcuts)
- [Tech Stack](#tech-stack)
- [Application Details](#application-details)
- [Project Structure](#project-structure)
- [Settings and User Data](#settings-and-user-data)
- [Build from Source](#build-from-source)
- [Testing and Quality](#testing-and-quality)
- [Release Pipeline](#release-pipeline)
- [Changelog](#changelog)
  - [Version 2.2.9](#version-229)
  - [Version 2.2.8](#version-228)
  - [Version 2.2.7](#version-227)
  - [Version 2.2.6](#version-226)
  - [Version 2.2.5](#version-225)
- [Credits and License](#credits-and-license)
- [Developer and Support](#developer-and-support)

---

## Overview

**CCloud GUI** is a native desktop client for the CCloud movie and series catalog. It brings browsing, search, streaming, downloads, favorites, and continue-watching together in a single lightweight application for **Windows, Linux, and macOS**, with no browser, no Electron, and no runtime to install.

The interface is Persian and right-to-left by default, with a complete English mode. Movie and series details, synopses, cast lists, and episode lists stay right-aligned in both languages, and original titles and links are always shown in their native script.

Playback is handled by an integrated **libmpv** engine with a custom full-screen overlay: controls fade away while you watch, subtitles can be recolored and resized live, and hardware decoding is used when the system supports it.

> **Project status:** version `2.2.9` is the current release. Everything in this document describes the codebase on `master`, including improvements queued for the next version.

---

## Download Statistics

All counters below are **live badges powered by shields.io and GitHub Releases**. The all-time counter automatically sums downloads across **every published release and every attached asset**, so it stays accurate without any manual updates.

| Metric | Live counter |
| --- | --- |
| Total downloads (all releases, all assets) | [![Total downloads](https://img.shields.io/github/downloads/frank-vpl/CCloud-GUI/total?style=flat-square&logo=github&label=downloads&color=1F883D)](https://github.com/frank-vpl/CCloud-GUI/releases) |
| Latest release downloads | [![Latest release downloads](https://img.shields.io/github/downloads/frank-vpl/CCloud-GUI/latest/total?style=flat-square&logo=github&label=latest%20release&color=E5112A)](https://github.com/frank-vpl/CCloud-GUI/releases/latest) |
| Latest version | [![Latest version](https://img.shields.io/github/v/release/frank-vpl/CCloud-GUI?style=flat-square&logo=github&label=version&color=0969DA)](https://github.com/frank-vpl/CCloud-GUI/releases/latest) |
| GitHub stars | [![Stars](https://img.shields.io/github/stars/frank-vpl/CCloud-GUI?style=flat-square&logo=github&label=stars&color=F1C40F)](https://github.com/frank-vpl/CCloud-GUI/stargazers) |

---

## Download and Installation

Download the package for your platform from the [latest release](https://github.com/frank-vpl/CCloud-GUI/releases/latest):

| Target | Install | Portable |
| --- | --- | --- |
| Windows x64 | `CCloud-windows-setup.exe` | `CCloud-windows-portable.zip` |
| Linux x86_64 | `CCloud-linux-x86_64.deb` · `CCloud-linux-x86_64.rpm` | `CCloud-linux-x86_64.AppImage` · `CCloud-linux.tar.gz` |
| macOS Intel + Apple Silicon | `CCloud-macos-universal.dmg` | `CCloud-macos-universal.zip` |

### Windows

Run `CCloud-windows-setup.exe` to install for the current user, or extract the portable ZIP into a writable folder and keep the two DLLs beside the executable. The portable marker is `portable.flag`; portable mode keeps its data in a `CCloud-Data` folder next to the app.

Windows 10 and Windows 11 (64-bit) are supported. The C runtime is statically linked, so no separate Visual C++ redistributable is needed. Windows packages are unsigned, so SmartScreen may ask for confirmation on first run.

### Linux

Install the DEB or RPM with your distribution's package manager. libmpv and its media libraries are bundled inside every Linux package (`usr/lib/ccloud`), so playback works offline with no system libmpv to download; the package manager only resolves base system pieces (C/C++ runtime, graphics/driver and X11/Wayland client libraries, `zenity` for file dialogs, CA certificates), which a normal desktop install already has:

```bash
sudo apt install ./CCloud-linux-x86_64.deb   # Debian / Ubuntu
sudo dnf install ./CCloud-linux-x86_64.rpm   # Fedora / RHEL
```

Linux builds target **glibc 2.35 or later**, so **Debian 12 and Ubuntu 22.04 or newer** are supported.

All Linux formats (DEB, RPM, AppImage, tar.gz) carry the same bundled media libraries targeting glibc 2.35, so Debian 12 / Ubuntu 22.04 and newer play offline out of the box. The AppImage can run without FUSE through extraction:

```bash
chmod +x CCloud-linux-x86_64.AppImage
./CCloud-linux-x86_64.AppImage
# Without FUSE
./CCloud-linux-x86_64.AppImage --appimage-extract-and-run
# Or use the tar archive
tar -xzf CCloud-linux.tar.gz
./CCloud/AppRun
```

### macOS

Open the DMG and drag CCloud into Applications. For portable use, extract both `CCloud.app` and `CCloud.portable` into a writable folder. The build is universal (Intel + Apple Silicon), ad-hoc signed, and not notarized, so macOS may ask for confirmation on first launch. Avoid App Translocation by moving the app out of the Downloads folder before running it.

### Verify the checksum

Every release includes `SHA256SUMS.txt`. Verify your download before running it:

```bash
sha256sum -c SHA256SUMS.txt        # Linux
shasum -a 256 -c SHA256SUMS.txt    # macOS
```

```powershell
Get-FileHash .\CCloud-windows-setup.exe -Algorithm SHA256   # Windows
```

---

## Android Version

Looking for the mobile and TV experience? Download **CCloud for Android** — phones, tablets, and Android TV with remote control support — from [frank-vpl/CCloud-Android](https://github.com/frank-vpl/CCloud-Android). Favorites can be exported from one app and imported into the other.

---

## Features

### Catalog and Discovery

- Browse movies and series with poster grids, a hero carousel, and Persian synopses.
- Filter by **genre** and **country**, and sort by recency, year, or IMDb score.
- Search in Persian or English from anywhere with `Ctrl+K` / `Cmd+K`.
- Mirror-aware networking: if the main catalog server is unavailable, fallback mirrors are tried automatically.
- The home and browse screens share matching requests, and up to ten successful first pages or season lists are cached in memory for two minutes. Use **Refresh** to fetch an updated list immediately.

<table>
<tr>
<td width="50%"><img src="docs/home.png" alt="Right-to-left home catalog with Persian synopses"></td>
<td width="50%"><img src="docs/details.png" alt="Movie details with the copy button and favorite confirmation"></td>
</tr>
<tr>
<td align="center"><b>Home and browsing</b><br>Persian titles and poster grid</td>
<td align="center"><b>Details and quality selection</b><br>Film details and sources</td>
</tr>
</table>

### Series, Seasons, and Episodes

- Full season and episode lists with quick play on the episode artwork.
- **Quality & download** opens every available source for an episode or movie.
- A missing episode description never prevents a season from opening, and unavailable episodes are clearly marked.
- Continue watching resumes the exact position and can autoplay the next episode.

<details>
<summary><strong>Seasons and episodes screenshot</strong></summary>

<img src="docs/episodes.png" width="100%" alt="Persian episode list with quick play, resolution choices and an unavailable episode">

</details>

### Playback Engine

- Integrated **libmpv** playback for catalog streams, direct HTTP(S) links, HLS/DASH manifests, and local files.
- Full-screen player with a custom overlay that fades while watching; a paused video or open panel keeps the controls visible.
- Fit and fill modes, aspect and zoom control, playback speed, looping, frame capture, and audio/subtitle track selection with timing adjustment.
- Hardware decoding when supported, with a selectable software rendering height (480, 720, or 1080 lines).
- The display and system stay awake during video playback on Windows, Linux, and macOS; pausing, ending, or leaving the player releases the request, and audio-only playback never holds the display on.
- Buffered seek bar, volume control, and complete keyboard operation.

### Subtitles

- Choose subtitle tracks, size, and timing during playback.
- Eight color swatches or a custom RGB color with live preview; size and color are saved for the next playback.
- Color changes apply to text subtitles; burned-in subtitles are part of the picture and bitmap tracks cannot be recolored.

<img src="docs/subtitles.png" alt="Subtitle controls with live color preview, swatches, size and timing" width="100%">

### Favorites, History, and Continue Watching

- Tap the heart on a poster or the main banner to add or remove a favorite, with a short confirmation naming the title.
- Import and export favorites as JSON, compatible with the Android app.
- Watch history and resume positions are stored locally; continue a movie or jump to the next episode.
- **Copy movie/series details** copies the title, metadata, and full description as plain text; **Copy link** copies the stream URL.

### Downloads and Resume

<img src="docs/downloads.png" width="100%" alt="Persian download manager showing active, paused, failed and completed transfers">

1. Choose **Download** next to a quality and pick a filename. The manager runs up to two transfers at once, and a duplicate URL or destination cannot create another pending job.
2. Open **Downloads** to search by title or file name, filter by state, and see progress, transfer speed, and estimated time remaining.
3. **Pause** keeps the partial file; **Resume** and **Retry** reuse the same row. After a restart, unfinished work stays paused until you resume it.
4. The trash icon asks for confirmation. Deleting a pending entry clears only its partial file; for a completed download, **Remove from list** keeps the media while **Delete file** removes it permanently.

Downloads are resumable with HTTP byte ranges and `If-Range` validation. If a server does not support resume, the transfer restarts from zero; a completed file never replaces a different file at the chosen path. Manifests such as HLS or DASH can be streamed, but the downloader does not flatten playlists into a single video.

### Interface and Localization

- Persian RTL and English interfaces, with dark, light, and system appearance.
- The Vazirmatn font and chosen appearance are active from the first frame.
- Custom-drawn title bar and window controls; the player always uses a dark overlay.
- Short toast messages appear at the bottom of the window and can be dismissed early.

<details>
<summary><strong>English navigation with right-aligned movie details</strong></summary>

<img src="docs/english-rtl.png" width="100%" alt="Right-aligned movie title, cast and Persian synopsis with English menus and a copy confirmation">

</details>

### In-App Updates

**Settings → Check for updates** compares your version with the latest GitHub release. When running as an **AppImage** on Linux, the update can be downloaded, verified against the release `SHA256SUMS.txt`, installed in place, and relaunched from inside the app. On other platforms the release page is opened for a manual download.

---

## Keyboard Shortcuts

| Control | Action |
| --- | --- |
| Space or single click | Play or pause |
| F, F11 or double click | Toggle fullscreen |
| Z | Switch between the full picture and filling the screen |
| C or the caption icon | Open subtitle tracks, colors, size and timing |
| Left / right | Seek by ten seconds |
| Up / down | Change volume by five points |
| M | Mute or restore the previous volume |
| Escape | Close the current panel, then leave fullscreen, then return to the catalog |
| Ctrl+K / Cmd+K | Focus catalog search |

---

## Tech Stack

| Layer | Technology |
| --- | --- |
| Language | Rust (2021 edition) |
| UI framework | egui / eframe 0.31 (Glow renderer, OpenGL) |
| Playback | libmpv, dynamically loaded (0.35+) |
| HTTP client | reqwest with rustls |
| Serialization | serde / serde_json |
| Images | image crate (JPEG, PNG, WebP, GIF) |
| Text layout | unicode-bidi, Vazirmatn font |
| Windows packaging | NSIS installer, portable ZIP, static C runtime |
| Linux packaging | nfpm (DEB/RPM), AppImage, tar.gz |
| macOS packaging | Universal binary, DMG, ad-hoc signing |
| CI / CD | GitHub Actions (Windows, Linux, macOS runners) |

---

## Application Details

| Item | Value |
| --- | --- |
| Current version | `2.2.9` |
| Platforms | Windows 10/11 x64 · Linux x86_64 (Debian 12+, Ubuntu 22.04+) · macOS Intel + Apple Silicon |
| Interface languages | Persian (RTL, default) and English |
| Data file | `CCloud-Rust/library.json` in the local app data directory |
| Portable data | `CCloud-Data/library.json` beside the portable marker |
| License | MIT |

---

## Project Structure

| Files | Role |
| --- | --- |
| [main](src/main.rs) · [app](src/app.rs) · [ui](src/ui.rs) | Native eframe window, pages, controls and themes |
| [cinema](src/cinema.rs) · [player](src/player.rs) | Player overlay, input, libmpv FFI and bounded frame queue |
| [film](src/film.rs) · [rtl](src/rtl.rs) | Persian metadata extraction, joining and bidirectional layout |
| [api](src/api.rs) · [model](src/model.rs) | Catalog adapter, preferences, library and migration |
| [images](src/images.rs) · [downloads](src/downloads.rs) | Texture cache and resumable direct downloads |
| [transfers](src/app/transfers.rs) · [toast](src/toast.rs) | Download cards, filters, confirmation dialogs and RTL notifications |
| [qa](src/qa.rs) | Test-only renderer for egui draw lists |
| [packaging](packaging) · [scripts](scripts) | NSIS, Windows resources, Linux packaging and macOS frameworks |

---

## Settings and User Data

[Example data file](docs/settings.example.json) · [Rust defaults](src/model.rs) · [Settings screen](src/app.rs)

The app writes `CCloud-Rust/library.json` beneath the user's local application data directory. Windows and macOS portable mode use `CCloud-Data/library.json` beside the marker. Back up your existing file before editing, and edit only the `preferences` object while the application is closed.

| Key | Default | Meaning |
| --- | --- | --- |
| `theme` | `Dark` | Dark, Light or System |
| `persian` | true | Persian RTL navigation and film text |
| `fullscreen_on_play` | true | Open playback in full screen |
| `subtitle_color` | [255, 255, 255] | Red, green and blue values from 0 through 255 |
| `subtitle_scale` | 1.0 | Text scale from 0.5 to 2.5 |
| `volume`, `speed` | 75, 1.0 | Last saved volume and playback rate |
| `player_height` | 720 | Software rendering height |
| `hardware` | true | Attempt hardware copy-back decoding |
| `autoplay`, `resume` | true | Next episode and previous position |
| `api_root`, `api_key` | empty | Use the original public catalog configuration |
| `mirrors` | true | Allow fallback when using the default API root |

A custom service URL disables the upstream mirrors. A custom API key is stored locally in plain text, and the pending-downloads list includes source URLs that may contain private tokens — keep the data file private and out of version control. The catalog depends on third-party availability.

---

## Build from Source

Install stable Rust, Cargo, and your system's C/C++ toolchain. Python 3.11+ is required for packaging. The app dynamically loads libmpv 0.35+ for playback; point `CCLOUD_MPV_LIBRARY` to an absolute path for a compatible library.

```bash
cargo fmt --all -- --check
cargo test --locked
cargo run --release --locked
```

| Platform | Local prerequisites | Package from a clean checkout |
| --- | --- | --- |
| Windows x64 | Visual Studio Desktop C++, Windows SDK, 7-Zip, curl, NSIS 3 and Python in a Developer PowerShell | `./scripts/build.ps1` |
| Ubuntu 22.04 x64 | Packages below, Python 3.11+, Rust | `bash scripts/build.sh` |
| macOS | Xcode command line tools, rustup, zip, curl and Python 3.11+ | `bash scripts/build.sh` |

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config curl python3 libmpv1 zenity \
  libx11-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libgl1-mesa-dev libxcb-shape0-dev libxcb-xfixes0-dev imagemagick squashfs-tools ffmpeg
```

The packaging scripts create `stage/` and `dist/`; use a fresh checkout for a new build. Packaging downloads checksum-pinned media components and tools. Raw Cargo builds need a separately installed engine: on macOS, Homebrew users can install mpv for development; on Windows, place a compatible `libmpv-2.dll` with its dependencies beside the executable.

---

## Testing and Quality

```bash
cargo fmt --all -- --check
cargo test --locked
```

The Linux workflow generates two short test videos with FFmpeg. Set `CCLOUD_PLAYER_TEST_FILE` for frame, pause, and seek checks; `CCLOUD_SUBTITLE_TEST_FILE` to a black video with a same-name SRT for the red-to-green pixel test; `CCLOUD_DOWNLOAD_TEST=1` for local HTTP transfers, interruption, queue restore, range handling, and deletion; and `CCLOUD_LIVE_TEST=1` for live catalog checks. Fixture-dependent tests return early when the variables are unset.

The screenshots in this README are headless renders of the actual UI. The download manager uses simulated transfers, the episode example uses test records, and the player examples use catalog artwork with a sample timeline. No films are bundled.

---

## Release Pipeline

Releases are built by the manual [GitHub Actions workflow](.github/workflows/build.yaml), with [version validation](scripts/version.py), [packaging](scripts/package.py), and [artifact verification](scripts/verify.py).

1. Go to **Actions → CCloud • Build all platforms → Run workflow** and select a trusted branch.
2. Enter a version such as `2.2.9` or `v2.2.9`.
3. Leave **Publish** off to keep outputs in the run's artifact list. Turn it on to create a new tag and GitHub release with all eight packages, a versioned source ZIP, and SHA-256 checksums. Use a fresh tag for every release.
4. Download the operating-system artifact you need, or the combined **Release-VERSION** artifact. Extract the outer Actions ZIP before opening a package.

The Windows runner uploads the portable ZIP; a separate Ubuntu job builds the NSIS installer from that ZIP, tests it with 7-Zip, and uploads the setup. The Linux job builds on Ubuntu 22.04 so the binaries run on Debian 12 and Ubuntu 22.04 or newer. Version stamping updates the build checkout, Cargo lockfile, app label, installer metadata, Linux packages, and macOS bundle; it does not push edits back to the branch, and a published tag points to the chosen commit.

---

## Changelog

### Version 2.2.9

- **Screen stays awake during playback:** the desktop player now asks Windows, Linux, and macOS to keep the display and system awake while a video is playing or buffering, so the screen no longer turns off or locks mid-film after the idle timeout. Pausing, ending, minimizing, or leaving the player releases the request; audio-only playback keeps only the system awake, and manual sleep or closing the laptop lid is not blocked.
- **Offline Linux bundle:** DEB, RPM, AppImage, and tar.gz now ship libmpv and its transitive media libraries preinstalled in `usr/lib/ccloud` (glibc 2.35 floor, Debian 12 / Ubuntu 22.04 and newer), so playback needs no internet and no system libmpv. Only base system pieces remain external: the C/C++ runtime, graphics/driver libraries (OpenGL/EGL/Vulkan/VA-API/VDPAU/DRM), X11/Wayland client libraries, `zenity` for file dialogs, and CA certificates.
- **Graphical release downloads:** release notes now carry a Veloce-style Downloads table with per-OS badge buttons and download counters for every package, the source ZIP, and the SHA-256 checksums.

### Version 2.2.8

- **Window controls stay put:** in Persian mode the minimize, maximize and close buttons no longer mirror to the left side of the title bar with the right-to-left layout. Window chrome now always matches native Windows — brand on the left, minimize, maximize and close on the right in that order — while the catalog itself stays fully right-to-left.

### Version 2.2.7

- **Smoother playback:** the video frame is now rendered straight into the buffer handed to the interface, removing two full-frame copies per frame; mpv wakes the player the moment a frame is ready instead of being polled, frame timing is reported back to mpv, track information is refreshed less often, and the stream cache keeps about two minutes ahead so network bursts stall less. This is still the portable software render path, not yet a zero-copy GPU path.

### Version 2.2.6

- **Windows click offset fix:** on some Windows systems the undecorated window kept a native caption frame, so the interface was drawn about one title-bar height below the pointer and the row under the cursor was not the one highlighted or clicked, while maximized looked fine. The window is now kept truly borderless, so clicks land exactly where they are drawn in windowed mode too.

### Version 2.2.5

- **AppImage self-update:** check for updates in Settings, then download, checksum-verify, install, and relaunch the new AppImage from inside the app.
- **Debian 12 and Ubuntu 22.04 support:** Linux builds now target glibc 2.35, and the player also finds the older `libmpv.so.1`.
- **Windows 10 startup fixes:** an application manifest declares Windows 10/11 support, the C runtime is statically linked, and startup failures are written to `ccloud-error.log` in the temp folder.
- **Playback link fix:** file names containing brackets such as `[01]episode.mkv` are percent-encoded, so those movies and episodes play correctly.
- **Linux dependencies:** DEB and RPM packages now declare the X11 and Wayland runtime libraries explicitly.

---

## Credits and License

CCloud by **Hossein Pira**. Based on [code3-dev/CCloud-GUI](https://github.com/code3-dev/CCloud-GUI) at commit `751e1f0`. The Rust client is distributed under the [MIT License](LICENSE). Vazirmatn is included under the [SIL Open Font License](assets/OFL-Vazirmatn.txt). See [third-party notices](packaging/THIRD-PARTY.txt) for media libraries and source locations. Catalog artwork remains with its respective owners. Use authorized media and review distribution requirements before public releases.

---

## Developer and Support

- **Developer:** Hossein Pira
- **Telegram:** [@h3dev](https://t.me/h3dev)
- **GitHub:** [@frank-vpl](https://github.com/frank-vpl)
- **Email:** [h3dev.pira@gmail.com](mailto:h3dev.pira@gmail.com)
- **Android app:** [frank-vpl/CCloud-Android](https://github.com/frank-vpl/CCloud-Android)
- **Telegram bot:** [@CCloudTV_bot](https://t.me/CCloudTV_bot)
