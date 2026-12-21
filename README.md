<div align="center">
  <img src="assets/logo.png" width="72" alt="CCloud">
  <h1>CCloud GUI</h1>
  <p><strong>by Hossein Pira</strong> · Rust desktop player · فارسی / English</p>
  <p><a href="#downloads">Downloads</a> &nbsp;·&nbsp; <a href="#build">Build all platforms</a> &nbsp;·&nbsp; <a href="#playback">Player</a> &nbsp;·&nbsp; <a href="#settings">Settings</a> &nbsp;·&nbsp; <a href="#development">Development</a></p>
  <img src="docs/player.png" width="100%" alt="Full-screen CCloud playback with disappearing controls and a buffered seek bar">
</div>

<div dir="rtl">

## سینمای شخصی با رابط فارسی

اپلیکیشن **CCloud** یک برنامهٔ بومی دسکتاپ برای مرور فیلم و سریال و پخش فایل یا آدرس مستقیم است. کنترل‌های پخش روی تصویر قرار می‌گیرند و هنگام تماشا محو می‌شوند. برای تغییر رنگ، کلید **C** را بزنید و یک رنگ آماده یا ترکیب دلخواه قرمز، سبز و آبی را انتخاب کنید. اندازه و رنگ برای پخش‌های بعدی ذخیره می‌شوند.

فونت وزیرمتن و ظاهر انتخابی از اولین نمایش پنجره فعال می‌شوند. در صفحهٔ سریال، روی تصویر هر قسمت بزنید تا پخش شود. برای انتخاب کیفیت یا ذخیرهٔ فایل، «کیفیت و دانلود» را باز کنید. اگر قسمت تازه‌ای منتشر شده، از «بازخوانی» استفاده کنید.

پخش‌کننده در حالت تمام‌صفحه، تمام پنجره را می‌پوشاند. کلید <code>F</code> یا <code>F11</code> و دوبار کلیک روی تصویر، حالت تمام‌صفحه را تغییر می‌دهند. برای پر کردن صفحه، <code>Z</code> را بزنید. ممکن است بخشی از کناره‌های فیلم بریده شود. با زدن دوبارهٔ همین کلید، قاب کامل را می‌بینید.

با لمس قلب، پیام افزودن یا حذف همراه با نام اثر نمایش داده می‌شود. در صفحهٔ جزئیات، «کپی متن فیلم» یا «کپی متن سریال» عنوان، مشخصات و توضیحات کامل را در کلیپ‌بورد قرار می‌دهد.

جزئیات فیلم و سریال، توضیحات، نام بازیگران و فهرست قسمت‌ها در هر دو زبان راست‌چین هستند. پیام‌های کوتاه پایین پنجره نمایش داده می‌شوند. برای بستن زودتر پیام، روی ضربدر بزنید.

در «دانلودها» می‌توانید یک دانلود یا همهٔ دانلودها را متوقف کنید و ادامه دهید. بعد از باز کردن دوبارهٔ برنامه، دانلودهای نیمه‌کاره در حالت توقف می‌مانند. اگر سرور ادامهٔ دانلود را پشتیبانی نکند، دریافت فایل از ابتدا شروع می‌شود. برای فایل کامل، «حذف از فهرست» فایل را نگه می‌دارد و «پاک کردن فایل» آن را برای همیشه از دیسک حذف می‌کند.

برای ساخت همهٔ نسخه‌ها، محتوای کامل سورس را با پوشهٔ مخفی <code>.github</code> در ریشهٔ مخزن قرار دهید. پس از ورود فایل گردش کار به شاخهٔ پیش‌فرض، در بخش <b>Actions</b> گزینهٔ <b>CCloud • Build all platforms</b> و سپس <b>Run workflow</b> را انتخاب کنید. شمارهٔ نسخه، مثلاً <code>2.2.4</code>، را بنویسید. با خاموش بودن گزینهٔ <code>publish</code> خروجی‌ها فقط در قسمت <b>Artifacts</b> همان اجرا قرار می‌گیرند.

</div>

<table>
<tr>
<td width="50%"><img src="docs/home.png" alt="Right-to-left home catalog with Persian synopses"></td>
<td width="50%"><img src="docs/details.png" alt="Movie details with the copy button and favorite confirmation"></td>
</tr>
<tr>
<td align="center"><b>خانه و مرور فیلم‌ها</b><br>Persian titles and poster grid</td>
<td align="center"><b>جزئیات و انتخاب کیفیت</b><br>Film details and sources</td>
</tr>
</table>

<details>
<summary><strong>فصل‌ها و قسمت‌ها · Series and episodes</strong></summary>

<img src="docs/episodes.png" width="100%" alt="Persian episode list with quick play, resolution choices and an unavailable episode">

A missing episode description no longer prevents a season from opening. The home and browse screens share matching requests. The app keeps up to ten successful first pages or season lists in memory for two minutes. Use **Refresh** to fetch an updated list immediately.

</details>

## What you can do

- Browse movies, series, seasons, episodes, genres and countries. Search in Persian or English and sort by recency, year or IMDb score. The country selector excludes Iran. Production metadata stays intact. The TV section is removed.
- Select the heart on a poster or the main banner to add or remove a favorite. A short confirmation shows the title. Import or export favorites, resume a movie or continue to the next episode.
- Choose **Copy movie details** or **Copy series details** above the cover to copy the title, metadata and full description as plain text. The separate **Copy link** button copies the stream URL.
- Play a local file or a direct HTTP(S) source through libmpv. Choose a stream, subtitle and audio track, adjust timing, zoom, aspect and speed, loop the file or save a frame.
- Queue direct downloads, pause or resume them, retry failed transfers and play completed files in CCloud. A manifest such as HLS or DASH can be streamed when libmpv supports it. The downloader does not flatten playlists into a single video.
- Switch between Persian RTL and English, dark, light and system appearance. Movie and series content stays right-aligned in both languages, including the overview and episodes. The title bar and window controls are custom drawn. The player always uses a dark overlay.

<a id="downloads"></a>
## Download manager

<img src="docs/downloads.png" width="100%" alt="Persian download manager showing active, paused, failed and completed transfers">

1. Choose **Download** next to a quality and pick a new filename. The manager runs up to two transfers at once. A duplicate URL or destination cannot create another pending job.
2. Open **Downloads** to search by title or file name, filter by state, or see progress, transfer speed and the estimated time remaining. An animated bar means the server has not supplied a total yet.
3. **Pause** keeps the partial file. **Resume** and **Retry** reuse the same row. The bulk controls apply to all eligible jobs, including filtered entries. After a restart, unfinished work stays paused until you resume it.
4. The trash icon opens a confirmation. Deleting a pending entry clears only its partial file. For a completed download, choose **Remove from list** to keep the media or **Delete file** to delete it permanently. The folder icon opens its location.

The downloader stores a hidden file named `.ccloud-<id>.ccloud-part` beside each destination. It requests a byte range starting at the actual file length and sends an `If-Range` validator when available. A full HTTP 200 response restarts the transfer from byte zero. If the range is invalid or refused (412 or 416), CCloud requests a fresh copy once and checks the response before replacing the partial file. If a link expires, delete the pending entry and select the source again to get a new link. A completed file never replaces a different file at the chosen path.

<details>
<summary><strong>English navigation with right-aligned movie details</strong></summary>

<img src="docs/english-rtl.png" width="100%" alt="Right-aligned movie title, cast and Persian synopsis with English menus and a copy confirmation">
</details>

<a id="build"></a>
## Build a version in GitHub Actions

The repository includes [the manual workflow](.github/workflows/build.yaml), [version validation](scripts/version.py), [packaging](scripts/package.py) and [artifact verification](scripts/verify.py). Copy the **whole repository**, including hidden files. The YAML depends on the scripts, assets and Rust sources.

1. Put the files in the root of your GitHub repository. The default branch must contain the workflow. Enable GitHub Actions if it is disabled.
2. Go to **Actions → CCloud • Build all platforms → Run workflow** and select a trusted branch.
3. Enter a version such as `2.2.4` or `v2.2.4`. The inputs accept a major number from 1 to 9999, then two components from 0 to 99 without leading zeros.
4. Leave **Publish** off to keep outputs in the run’s artifact list. Turn it on only to create a new tag and GitHub release. The publish job uses the built-in GitHub token and needs permission to write repository contents. Use a fresh tag.
5. Download the operating-system artifact you need or the combined **Release-VERSION** artifact. The latter includes all eight packages, a versioned source ZIP and SHA-256 checksums. Extract the outer Actions ZIP before opening a package.

The Windows runner uploads the portable ZIP in **CCloud-VERSION-Windows-x64**. A separate Ubuntu job builds the NSIS installer from that ZIP, tests it with 7-Zip and uploads **CCloud-VERSION-Windows-Setup**. The portable ZIP remains available if setup fails. The installer job prints the compiler output with the failing NSIS line.

Version stamping updates the build checkout, Cargo lockfile, app label, installer metadata, Linux packages and macOS bundle. It does not push edits back to your branch. A published tag points to the chosen commit. The attached source ZIP contains the selected version.

| Target | Install | Portable |
| --- | --- | --- |
| Windows x64 | `CCloud-windows-setup.exe` | `CCloud-windows-portable.zip` |
| Linux x86_64 | `CCloud-linux-x86_64.deb` · `CCloud-linux-x86_64.rpm` | `CCloud-linux-x86_64.AppImage` · `CCloud-linux.tar.gz` |
| macOS Intel + Apple Silicon | `CCloud-macos-universal.dmg` | `CCloud-macos-universal.zip` |

### Running a package

**Windows** — Install for the current user or extract the entire portable ZIP into a writable folder. Keep the two DLLs beside the executable. The portable marker is `portable.flag`. The installer includes an uninstaller.

**Linux** — Install a DEB or RPM with the distribution's package manager so that it can resolve libmpv and the desktop dependencies. Linux builds target glibc 2.35 or later, so Debian 12 and Ubuntu 22.04 or newer are supported. The AppImage and tar archive include media libraries from the pinned upstream AppImage for glibc 2.39 or later; on older systems they automatically fall back to the system libmpv (install the `libmpv2` or `libmpv1` package). The AppImage can run without FUSE through extraction.

```bash
chmod +x CCloud-linux-x86_64.AppImage
./CCloud-linux-x86_64.AppImage
# Without FUSE
./CCloud-linux-x86_64.AppImage --appimage-extract-and-run
# Or use the tar archive
tar -xzf CCloud-linux.tar.gz
./CCloud/AppRun
```

**macOS** — Open the DMG and drag CCloud into Applications. For portable use, extract both `CCloud.app` and `CCloud.portable` into a writable folder. App translocation can affect access to files beside a downloaded app. Windows packages are unsigned. The macOS workflow uses ad-hoc signing and does not notarize releases. Review your platform's trust prompts before running.

<a id="playback"></a>
## Full-screen player

<img src="docs/subtitles.png" alt="Subtitle controls with live color preview, swatches, size and timing" width="100%">

The player opens full screen by default. Change this in **Settings → Playback & performance**. Fullscreen uses a separate opaque playback surface. On Windows, leaving fullscreen restores the previous maximized state. The default fit keeps the entire frame visible, so some movies have black bars. The renderer follows the window aspect ratio even while paused. Controls fade after about three seconds. Move the pointer to bring them back. A paused video or open panel keeps the controls visible.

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

Choose one of eight color swatches or open **Custom color** for RGB sliders. The preview updates as you drag. Color changes apply to text subtitles. Burned-in subtitles are part of the picture and bitmap tracks cannot be recolored this way. Some styled ASS cues may supply their own formatting.

Use **Video & quality** to change the source or switch between fit and fill. Fill can crop the picture. The software video surface supports 480, 720 or 1080 lines. Hardware decoding depends on the configured engine and system.

<a id="settings"></a>
## Settings and user data

[Example data file](docs/settings.example.json) · [Rust defaults](src/model.rs) · [Settings screen](src/app.rs)

The app writes `CCloud-Rust/library.json` beneath the user's local application data directory. Windows and macOS portable mode use `CCloud-Data/library.json` beside the marker. Back up your existing file before editing. The example contains empty history, favorites and downloads. To preserve your library, edit only the `preferences` object while the application is closed.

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

A custom service URL disables the upstream mirrors. A custom API key is stored locally in plain text. Keep credentials and real library files out of version control. The catalog depends on third-party availability. The local `pending_downloads` list includes the source URL, which may contain a private token, and the destination, quality and resume metadata. Keep this file private. Finishing or deleting the transfer removes its pending entry.

<a id="development"></a>
## Build from source

Install stable Rust, Cargo and your system's C/C++ toolchain. Python 3.11+ is required for packaging. The app dynamically loads libmpv 0.35+ for playback. You can point `CCLOUD_MPV_LIBRARY` to an absolute path for a compatible library.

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
sudo apt-get install -y build-essential pkg-config curl python3 libmpv2 zenity \
  libx11-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libgl1-mesa-dev libxcb-shape0-dev libxcb-xfixes0-dev imagemagick squashfs-tools ffmpeg
```

The packaging scripts create `stage/` and `dist/`. Use a fresh checkout for a new build. Packaging downloads checksum-pinned media components and tools. Raw cargo builds need a separately installed engine. On macOS, Homebrew users can install mpv for development. On Windows place a compatible `libmpv-2.dll` with its dependencies beside the executable.

<details>
<summary><strong>Source map and test fixtures</strong></summary>

| Files | Role |
| --- | --- |
| [main](src/main.rs) · [app](src/app.rs) · [ui](src/ui.rs) | Native eframe window, pages, controls and themes |
| [cinema](src/cinema.rs) · [player](src/player.rs) | Player overlay, input, libmpv FFI and bounded frame queue |
| [film](src/film.rs) · [rtl](src/rtl.rs) | Persian metadata extraction, joining and bidirectional layout |
| [api](src/api.rs) · [model](src/model.rs) | Catalog adapter, preferences, library and migration |
| [images](src/images.rs) · [downloads](src/downloads.rs) | Texture cache and resumable direct downloads |
| [transfers](src/app/transfers.rs) · [toasts](src/toast.rs) | Download cards, filters, confirmation dialogs and RTL notifications |
| [qa](src/qa.rs) | Test-only renderer for egui draw lists |
| [packaging](packaging) · [scripts](scripts) | NSIS, Windows resources, Linux packaging and macOS frameworks |

The Linux workflow generates two short test videos with FFmpeg. Set `CCLOUD_PLAYER_TEST_FILE` for frame, pause and seek checks. Set `CCLOUD_SUBTITLE_TEST_FILE` to a black video with a same-name SRT for the red-to-green pixel test. Set `CCLOUD_DOWNLOAD_TEST=1` to test local HTTP transfers, interruption, restoring the queue, range handling and deletion. Opt in to live catalog checks with `CCLOUD_LIVE_TEST=1`. Fixture-dependent tests return early when the variables are unset.

The playback tests simulate a 1920 × 1020 work area switching to 1920 × 1080, check every rendered pixel with the controls hidden, and verify Windows maximize and fullscreen command order. For a native smoke test on Windows, maximize the app, play a local video, wait for the controls to fade and inspect the bottom edge. Press Esc to restore the maximized window and F11 to enter fullscreen again.

The screenshots are headless renders of the actual UI. The download manager uses simulated transfers. The episode example uses test records to show how the app handles a missing stream. The player examples use catalog artwork and a sample timeline to demonstrate the controls. The decoder tests use generated video. No films are bundled.

</details>

## Credits and licensing

CCloud by **Hossein Pira**. Based on [code3-dev/CCloud-GUI](https://github.com/code3-dev/CCloud-GUI) at commit `751e1f0`. The Rust client is distributed under [MIT](LICENSE). Vazirmatn is included under [SIL OFL](assets/OFL-Vazirmatn.txt). See [third-party notices](packaging/THIRD-PARTY.txt) for media libraries and source locations. Catalog artwork remains with its respective owners. Use authorized media and review distribution requirements before public releases.
