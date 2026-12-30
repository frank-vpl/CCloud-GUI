// Native in-process libmpv player. No external player process is needed.
// The software render API provides portable frames to egui on Windows/macOS/Linux.
// All FFI calls and surface ownership stay on one worker thread.
//
// Render-path budget per frame (720p default, 1080p max): mpv decodes
// (hardware copy-back when enabled), converts/scales/subtitles in
// software into one RGB0 buffer, and that same buffer is handed to egui
// as the texture image with no intermediate copy. A true zero-copy GPU
// path would need mpv's OpenGL render API on the UI thread, which means
// moving engine ownership out of this worker; until then the copies
// below are the floor for this architecture.
use crate::model::Preferences;
use eframe::egui;
use libloading::Library;
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    ptr,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
type Handle = *mut c_void;
#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct Event {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}
#[repr(C)]
struct EndFile {
    reason: c_int,
    error: c_int,
}
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub selected: bool,
}
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub ready: bool,
    pub loading: bool,
    pub paused: bool,
    pub ended: bool,
    pub pos: f64,
    pub duration: f64,
    pub volume: f64,
    pub speed: f64,
    pub tracks: Vec<Track>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub video: String,
    pub audio: String,
    pub has_video: bool,
    pub has_audio: bool,
    pub cache: f64,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            ready: false,
            loading: true,
            paused: false,
            ended: false,
            pos: 0.0,
            duration: 0.0,
            volume: 75.0,
            speed: 1.0,
            tracks: Vec::new(),
            error: None,
            notice: None,
            video: String::new(),
            audio: String::new(),
            has_video: false,
            has_audio: false,
            cache: 0.0,
        }
    }
}
pub fn subtitle_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}
pub enum Command {
    Load(String, f64),
    Toggle,
    Pause(bool),
    FrameAspect(f32),
    Seek(f64),
    Skip(f64),
    Volume(f64),
    Speed(f64),
    Set(String, String),
    Subtitle(String),
    Screenshot(String),
    Wake,
    Shutdown,
}
pub struct Frame {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}
impl Frame {
    /// Hand the frame buffer to egui as its texture image, in place.
    ///
    /// The worker renders `rgb0` and forces the padding byte to 255, so
    /// the bytes already are opaque premultiplied RGBA — exactly
    /// `Color32`'s `#[repr(C)] [u8; 4]` layout. Reinterpreting the
    /// allocation avoids the per-pixel copy and premultiply pass of
    /// `ColorImage::from_rgba_unmultiplied` on every frame.
    pub fn into_image(self) -> egui::ColorImage {
        let Self { size, rgba } = self;
        debug_assert_eq!(rgba.len(), size[0] * size[1] * 4);
        let mut rgba = std::mem::ManuallyDrop::new(rgba);
        // SAFETY: Color32 is repr(C) over [u8; 4] with alignment 1, so a
        // Vec<u8> of length 4n is a Vec<Color32> of length n with the
        // same allocation and capacity measured in elements.
        let pixels = unsafe {
            Vec::from_raw_parts(
                rgba.as_mut_ptr().cast::<egui::Color32>(),
                rgba.len() / 4,
                rgba.capacity() / 4,
            )
        };
        egui::ColorImage { size, pixels }
    }
}

/// Force the `rgb0` padding byte of every pixel to opaque, in place.
///
/// mpv's software formats are only `rgb0`/`bgr0`/`0bgr`/`0rgb`; the
/// fourth byte is padding (written as 0), so it must be set before the
/// buffer can be read as RGBA. Unrolled over 16 bytes so the compiler
/// can vectorize the stores.
fn force_opaque(rgba: &mut [u8]) {
    let mut chunks = rgba.chunks_exact_mut(16);
    for chunk in &mut chunks {
        chunk[3] = 255;
        chunk[7] = 255;
        chunk[11] = 255;
        chunk[15] = 255;
    }
    for pixel in chunks.into_remainder().chunks_exact_mut(4) {
        pixel[3] = 255;
    }
}
// Render for the actual window aspect so mpv computes letterboxing and
// subtitle placement just once. Keep each RGB0 row aligned to 64 bytes.
fn frame_size(height: u32, aspect: f32) -> [usize; 2] {
    let aspect = aspect.clamp(0.25, 8.);
    let height = height.clamp(360, 1080) as f32;
    let width = (height * aspect / 16.).floor().clamp(1., 240.) * 16.;
    [width as usize, (width / aspect).round() as usize]
}

pub struct Player {
    aspect: f32,
    tx: mpsc::Sender<Command>,
    state: Arc<Mutex<Snapshot>>,
    frames: mpsc::Receiver<Frame>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Player {
    #[cfg(test)]
    pub(crate) fn fixture() -> Self {
        Self {
            tx: mpsc::channel().0,
            frames: mpsc::sync_channel(1).1,
            state: Arc::new(Mutex::new(Snapshot {
                loading: false,
                ready: true,
                ..Default::default()
            })),
            worker: None,
            aspect: 16. / 9.,
        }
    }

    pub fn start(location: String, start: f64, prefs: Preferences, ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let tx_wake = tx.clone();
        let (frame_tx, frames) = mpsc::sync_channel(2);
        let state = Arc::new(Mutex::new(Snapshot::default()));
        let st = state.clone();
        let worker = thread::spawn(move || {
            let res = Engine::new(&prefs);
            match res {
                Ok(mut m) => m.run(
                    location,
                    start,
                    rx,
                    frame_tx,
                    st.clone(),
                    ctx.clone(),
                    prefs.player_height,
                    tx_wake,
                ),
                Err(e) => {
                    if let Ok(mut s) = st.lock() {
                        s.error = Some(e);
                        s.loading = false;
                    }
                }
            }
            ctx.request_repaint();
        });
        Self {
            tx,
            state,
            frames,
            worker: Some(worker),
            aspect: 16. / 9.,
        }
    }
    pub fn resize(&mut self, size: egui::Vec2) {
        if size.x < 1. || size.y < 1. || !size.is_finite() {
            return;
        }
        let aspect = size.x / size.y;
        if (self.aspect - aspect).abs() > 0.0001 {
            self.aspect = aspect;
            self.send(Command::FrameAspect(aspect));
        }
    }
    pub fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }
    pub fn snapshot(&self) -> Snapshot {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
    pub fn frame(&self) -> Option<Frame> {
        self.frames.try_iter().last()
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            // The test harness may exit as soon as the last test returns.
            // Finish freeing the render context and libmpv before that happens.
            #[cfg(test)]
            if let Err(panic) = worker.join() {
                if !thread::panicking() {
                    std::panic::resume_unwind(panic);
                }
            }

            // In the desktop app keep the UI responsive while closing a stream.
            #[cfg(not(test))]
            thread::spawn(move || {
                let _ = worker.join();
            });
        }
    }
}
struct Engine {
    _lib: Vec<Library>,
    h: Handle,
    r: Handle,
    destroy: unsafe extern "C" fn(Handle),
    option: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(Handle, *const *const c_char) -> c_int,
    get: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    set: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    free: unsafe extern "C" fn(*mut c_void),
    wait: unsafe extern "C" fn(Handle, f64) -> *const Event,
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    update: unsafe extern "C" fn(Handle) -> u64,
    render: unsafe extern "C" fn(Handle, *mut Param) -> c_int,
    render_free: unsafe extern "C" fn(Handle),
    set_update_callback:
        unsafe extern "C" fn(Handle, Option<extern "C" fn(*mut c_void)>, *mut c_void),
    report_swap: unsafe extern "C" fn(Handle),
    wake: Option<Box<mpsc::Sender<Command>>>,
}

/// mpv render update callback: a new frame is ready to render.
///
/// Called from mpv's own thread; it only wakes the worker through the
/// command channel so the frame is rendered immediately instead of on
/// the next polling tick.
extern "C" fn on_render_update(userdata: *mut c_void) {
    if userdata.is_null() {
        return;
    }
    // SAFETY: userdata is the boxed sender registered in `run`, kept
    // alive in the engine until the callback is unregistered in Drop.
    let sender = unsafe { &*(userdata as *const mpsc::Sender<Command>) };
    let _ = sender.send(Command::Wake);
}
fn safe_c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}
fn p(kind: i32, data: *mut c_void) -> Param {
    Param { kind, data }
}
impl Engine {
    fn new(prefs: &Preferences) -> Result<Self, String> {
        unsafe {
            let mut candidates = Vec::new();
            let mut preloaded: Vec<Library> = Vec::new();
            if let Ok(path) = std::env::var("CCLOUD_MPV_LIBRARY") {
                candidates.push(std::path::PathBuf::from(path));
            } else if cfg!(target_os = "linux") {
                // Offline bundle: Linux packages ship libmpv and its
                // media libraries in ../lib/ccloud (DEB/RPM/AppImage/
                // tar). Preload them by path in dependency order so
                // libmpv's DT_NEEDED entries resolve to the bundled
                // copies without rpath or LD_LIBRARY_PATH.
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(dir) = exe.parent() {
                        for bundle in [dir.join("../lib/ccloud"), dir.join("lib/ccloud")] {
                            let mut libs: Vec<std::path::PathBuf> =
                                std::fs::read_dir(&bundle)
                                    .map(|entries| {
                                        entries
                                            .flatten()
                                            .map(|e| e.path())
                                            .filter(|p| {
                                                p.file_name()
                                                    .is_some_and(|n| {
                                                        n.to_string_lossy().contains(".so")
                                                    })
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default();
                            if libs.is_empty() {
                                continue;
                            }
                            libs.sort();
                            for _ in 0..libs.len() {
                                let before = libs.len();
                                libs.retain(|path| match Library::new(path) {
                                    Ok(lib) => {
                                        preloaded.push(lib);
                                        false
                                    }
                                    Err(_) => true,
                                });
                                if libs.is_empty() || libs.len() == before {
                                    break;
                                }
                            }
                            for name in ["libmpv.so.2", "libmpv.so.1", "libmpv.so"] {
                                candidates.push(bundle.join(name));
                            }
                            break;
                        }
                    }
                }
            }
            let names = if cfg!(target_os = "windows") {
                vec!["mpv-2.dll", "libmpv-2.dll"]
            } else if cfg!(target_os = "macos") {
                vec![
                    "libmpv.2.dylib",
                    "/opt/homebrew/lib/libmpv.2.dylib",
                    "/usr/local/lib/libmpv.2.dylib",
                    "libmpv.dylib",
                ]
            } else {
                vec!["libmpv.so.2", "libmpv.so.1", "libmpv.so"]
            };
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    #[cfg(target_os = "macos")]
                    for file in [
                        "libmpv.2.dylib",
                        "libmpv.dylib",
                        "Mpv.framework/Mpv",
                        "Libmpv.framework/Libmpv",
                    ] {
                        candidates.push(dir.join("../Frameworks").join(file));
                    }
                    for n in &names {
                        candidates.push(dir.join(n));
                    }
                }
            }
            candidates.extend(names.iter().map(std::path::PathBuf::from));
            let lib=candidates.iter().find_map(|n|Library::new(n).ok()).ok_or("libmpv 0.35+ was not found. Install libmpv or set CCLOUD_MPV_LIBRARY to the native library path.")?;
            macro_rules! sym {
                ($n:literal,$t:ty) => {
                    *lib.get::<$t>(concat!($n, "\0").as_bytes())
                        .map_err(|_| format!("Missing libmpv symbol: {}", $n))?
                };
            }
            let create = sym!("mpv_create", unsafe extern "C" fn() -> Handle);
            let init = sym!("mpv_initialize", unsafe extern "C" fn(Handle) -> c_int);
            let render_create = sym!(
                "mpv_render_context_create",
                unsafe extern "C" fn(*mut Handle, Handle, *mut Param) -> c_int
            );
            let option = sym!(
                "mpv_set_option_string",
                unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int
            );
            let destroy = sym!("mpv_terminate_destroy", unsafe extern "C" fn(Handle));
            let command = sym!(
                "mpv_command",
                unsafe extern "C" fn(Handle, *const *const c_char) -> c_int
            );
            let get = sym!(
                "mpv_get_property_string",
                unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char
            );
            let set = sym!(
                "mpv_set_property_string",
                unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int
            );
            let free = sym!("mpv_free", unsafe extern "C" fn(*mut c_void));
            let wait = sym!(
                "mpv_wait_event",
                unsafe extern "C" fn(Handle, f64) -> *const Event
            );
            let error_string = sym!(
                "mpv_error_string",
                unsafe extern "C" fn(c_int) -> *const c_char
            );
            let update = sym!(
                "mpv_render_context_update",
                unsafe extern "C" fn(Handle) -> u64
            );
            let render = sym!(
                "mpv_render_context_render",
                unsafe extern "C" fn(Handle, *mut Param) -> c_int
            );
            let render_free = sym!("mpv_render_context_free", unsafe extern "C" fn(Handle));
            let set_update_callback = sym!(
                "mpv_render_context_set_update_callback",
                unsafe extern "C" fn(Handle, Option<extern "C" fn(*mut c_void)>, *mut c_void)
            );
            let report_swap = sym!(
                "mpv_render_context_report_swap",
                unsafe extern "C" fn(Handle)
            );
            let h = create();
            if h.is_null() {
                return Err("Unable to create libmpv engine".into());
            }
            preloaded.push(lib);
            let mut m = Self {
                _lib: preloaded,
                h,
                r: ptr::null_mut(),
                destroy,
                option,
                command,
                get,
                set,
                free,
                wait,
                error_string,
                update,
                render,
                render_free,
                set_update_callback,
                report_swap,
                wake: None,
            };
            for (k, v) in [
                ("vo", "libmpv"),
                ("config", "no"),
                ("terminal", "no"),
                ("osc", "no"),
                ("input-default-bindings", "no"),
                ("idle", "yes"),
                ("keep-open", "no"),
                ("ytdl", "no"),
                ("hwdec", if prefs.hardware { "auto-copy" } else { "no" }),
                // Time-based cache: keep about two minutes of stream
                // ahead (and half a minute behind for quick rewinds)
                // instead of only a byte cap, so a slow network burst
                // does not stall playback. The byte caps still bound
                // memory on very high-bitrate streams.
                ("cache", "yes"),
                ("cache-secs", "120"),
                ("demuxer-readahead-secs", "60"),
                ("demuxer-max-bytes", "128MiB"),
                ("demuxer-max-back-bytes", "32MiB"),
                ("sub-auto", "fuzzy"),
                ("slang", "fa,fas,per,en"),
                ("audio-display", "no"),
                ("network-timeout", "30"),
                ("volume-max", "100"),
            ] {
                (m.option)(h, safe_c(k).as_ptr(), safe_c(v).as_ptr());
            }
            let rc = init(h);
            if rc < 0 {
                return Err(m.err(rc));
            }
            let api = safe_c("sw");
            let mut params = [p(1, api.as_ptr() as *mut _), p(0, ptr::null_mut())];
            let rc = render_create(&mut m.r, h, params.as_mut_ptr());
            if rc < 0 {
                return Err(format!(
                    "Cannot initialize the internal video renderer: {}",
                    m.err(rc)
                ));
            }
            m.prop("sub-ass-override", "force");
            m.prop("sub-color", &subtitle_hex(prefs.subtitle_color));
            m.prop(
                "sub-scale",
                &prefs.subtitle_scale.clamp(0.5, 2.5).to_string(),
            );
            m.prop("volume", &prefs.volume.to_string());
            m.prop("speed", &prefs.speed.to_string());
            Ok(m)
        }
    }
    fn err(&self, n: i32) -> String {
        unsafe {
            let p = (self.error_string)(n);
            if p.is_null() {
                format!("mpv error {n}")
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }
    fn cmd(&self, args: &[&str]) -> Result<(), String> {
        let cs: Vec<CString> = args.iter().map(|s| safe_c(s)).collect();
        let mut p: Vec<*const c_char> = cs.iter().map(|c| c.as_ptr()).collect();
        p.push(ptr::null());
        let n = unsafe { (self.command)(self.h, p.as_ptr()) };
        if n < 0 {
            Err(self.err(n))
        } else {
            Ok(())
        }
    }
    fn prop(&self, key: &str, value: &str) -> bool {
        unsafe { (self.set)(self.h, safe_c(key).as_ptr(), safe_c(value).as_ptr()) >= 0 }
    }
    fn str(&self, key: &str) -> String {
        unsafe {
            let p = (self.get)(self.h, safe_c(key).as_ptr());
            if p.is_null() {
                return String::new();
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.free)(p.cast());
            s
        }
    }
    fn num(&self, key: &str) -> f64 {
        self.str(key)
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .unwrap_or(0.0)
    }
    fn yes(&self, key: &str) -> bool {
        self.str(key) == "yes"
    }
    fn load(&self, path: &str, start: f64) -> Result<(), String> {
        // The start property is honored on the next file load; the loaded event also seeks.
        self.prop("pause", "no");
        self.cmd(&["loadfile", path, "replace"])?;
        if start > 0.0 {
            self.prop("start", &start.to_string());
        } else {
            self.prop("start", "none");
        }
        Ok(())
    }
    fn snapshot(&self, s: &mut Snapshot, tracks: bool) {
        if !s.ended || s.duration <= 0.0 {
            s.pos = self.num("time-pos");
            s.duration = self.num("duration");
        } else {
            s.pos = s.duration;
        }
        s.paused = self.yes("pause");
        s.volume = self.num("volume");
        s.speed = self.num("speed");
        s.cache = self.num("demuxer-cache-duration");
        let (width, height) = (self.num("width"), self.num("height"));
        s.video = format!(
            "{} × {}  {}",
            width as i64,
            height as i64,
            self.str("video-codec")
        );
        s.audio = self.str("audio-codec-name");
        // Sticky while loading so episode/quality transitions do
        // not drop the keep-awake guard between files; a ready
        // audio-only file clears has_video again.
        if width > 0.0 && height > 0.0 {
            s.has_video = true;
        } else if s.ready {
            s.has_video = false;
        }
        if !s.audio.is_empty() {
            s.has_audio = true;
        } else if s.ready {
            s.has_audio = false;
        }
        s.loading = !s.ended && s.error.is_none() && (!s.ready || self.yes("paused-for-cache"));
        if !tracks {
            return;
        }
        let count = (self.num("track-list/count") as usize).min(128);
        s.tracks = (0..count)
            .map(|i| {
                let prefix = format!("track-list/{i}");
                let get = |k: &str| self.str(&format!("{prefix}/{k}"));
                let title = get("title");
                let lang = get("lang");
                let codec = get("codec");
                let kind = get("type");
                let id = get("id");
                Track {
                    title: [title, lang, codec]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · "),
                    id,
                    kind,
                    selected: get("selected") == "yes",
                }
            })
            .collect();
    }
    fn run(
        &mut self,
        path: String,
        start: f64,
        rx: mpsc::Receiver<Command>,
        tx: mpsc::SyncSender<Frame>,
        state: Arc<Mutex<Snapshot>>,
        ctx: egui::Context,
        height: u32,
        tx_wake: mpsc::Sender<Command>,
    ) {
        // Wake the worker the moment mpv has a frame, instead of
        // discovering it on the next polling tick.
        let wake = Box::new(tx_wake);
        unsafe {
            (self.set_update_callback)(
                self.r,
                Some(on_render_update),
                (&*wake as *const mpsc::Sender<Command>).cast_mut().cast(),
            );
        }
        self.wake = Some(wake);
        let mut target = frame_size(height, 16. / 9.);
        let mut redraw = false;
        let mut pending_seek = start;
        let mut s = Snapshot::default();
        if let Err(e) = self.load(&path, start) {
            s.error = Some(e);
            s.loading = false;
        }
        let mut last = Instant::now() - Duration::from_secs(1);
        let mut last_tracks = Instant::now() - Duration::from_secs(2);
        let mut running = true;
        while running {
            loop {
                match rx.try_recv() {
                    Ok(c) => {
                        let mut result = Ok(());
                        let is_load = matches!(&c, Command::Load(..));
                        if !matches!(c, Command::FrameAspect(_) | Command::Wake) {
                            s.notice = None;
                        }
                        match c {
                            Command::FrameAspect(aspect) => {
                                let next = frame_size(height, aspect);
                                if next != target {
                                    target = next;
                                    redraw = true;
                                }
                            }
                            Command::Wake => {}
                            Command::Shutdown => {
                                running = false;
                                break;
                            }
                            Command::Load(path, start) => {
                                let (has_video, has_audio) = (s.has_video, s.has_audio);
                                s = Snapshot::default();
                                s.has_video = has_video;
                                s.has_audio = has_audio;
                                pending_seek = start;
                                result = self.load(&path, start);
                            }
                            Command::Toggle => result = self.cmd(&["cycle", "pause"]),
                            Command::Pause(v) => {
                                self.prop("pause", if v { "yes" } else { "no" });
                            }
                            Command::Seek(v) => {
                                result = self.cmd(&["seek", &v.max(0.0).to_string(), "absolute"])
                            }
                            Command::Skip(v) => {
                                result = self.cmd(&["seek", &v.to_string(), "relative"])
                            }
                            Command::Volume(v) => {
                                self.prop("volume", &v.clamp(0.0, 100.0).to_string());
                            }
                            Command::Speed(v) => {
                                self.prop("speed", &v.clamp(0.25, 4.0).to_string());
                            }
                            Command::Set(k, v) => {
                                if !self.prop(&k, &v) {
                                    result = Err(format!("Could not change {k}"));
                                }
                            }
                            Command::Subtitle(path) => {
                                result = self.cmd(&["sub-add", &path, "select"])
                            }
                            Command::Screenshot(path) => {
                                result = self.cmd(&["screenshot-to-file", &path, "subtitles"])
                            }
                        }
                        if let Err(e) = result {
                            if is_load {
                                s.error = Some(e);
                            } else {
                                s.notice = Some(e);
                            }
                        }
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        running = false;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
            if !running {
                break;
            }
            unsafe {
                loop {
                    let e = (self.wait)(self.h, 0.0);
                    if e.is_null() || (*e).event_id == 0 {
                        break;
                    }
                    match (*e).event_id {
                        1 => {
                            running = false;
                            break;
                        }
                        6 => {
                            s.ready = false;
                            s.loading = true;
                        }
                        7 => {
                            if !(*e).data.is_null() {
                                let end = &*((*e).data as *const EndFile);
                                if end.reason == 0 {
                                    s.ended = true;
                                } else if end.reason == 4 {
                                    s.error =
                                        Some(format!("Playback failed: {}", self.err(end.error)));
                                }
                            }
                            s.loading = false;
                        }
                        8 => {
                            s.ready = true;
                            s.loading = false;
                            if pending_seek > 0.0 {
                                let _ = self.cmd(&["seek", &pending_seek.to_string(), "absolute"]);
                                pending_seek = 0.0;
                            }
                        }
                        _ => {}
                    }
                }
            }
            // A paused stream may never signal another frame after a resize.
            if unsafe { (self.update)(self.r) } & 1 != 0 || (redraw && s.ready) {
                let [w, h] = target;
                // Render straight into the buffer that is sent to the
                // UI: no intermediate copy of the whole frame. Rows
                // are already 64-byte aligned (width is a multiple of
                // 16 pixels), which is what the software renderer wants.
                let mut rgba = vec![0u8; w * h * 4];
                let mut size = [w as c_int, h as c_int];
                let fmt = safe_c("rgb0");
                let mut stride = w * 4;
                let mut block = 0i32;
                let mut params = [
                    p(17, size.as_mut_ptr().cast()),
                    p(18, fmt.as_ptr() as *mut _),
                    p(19, (&mut stride as *mut usize).cast()),
                    p(20, rgba.as_mut_ptr().cast()),
                    p(12, (&mut block as *mut i32).cast()),
                    p(0, ptr::null_mut()),
                ];
                let res = unsafe { (self.render)(self.r, params.as_mut_ptr()) };
                if res >= 0 {
                    force_opaque(&mut rgba);
                    // Retry a paused resize if the previous frame is still queued.
                    let sent = tx.try_send(Frame { size: target, rgba }).is_ok();
                    redraw &= !sent;
                    if sent {
                        // Tell mpv the frame is on its way to the
                        // screen so its timing stays honest.
                        unsafe { (self.report_swap)(self.r) };
                    }
                    ctx.request_repaint();
                }
            }
            if last.elapsed() > Duration::from_millis(250) {
                // Track lists change rarely; reading every track
                // property four times a second steals worker time
                // from rendering. Refresh them about once a second.
                let tracks = last_tracks.elapsed() > Duration::from_millis(1000);
                if tracks {
                    last_tracks = Instant::now();
                }
                self.snapshot(&mut s, tracks);
                if let Ok(mut g) = state.lock() {
                    *g = s.clone();
                }
                ctx.request_repaint();
                last = Instant::now();
            }
            thread::sleep(Duration::from_millis(8));
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe {
            if !self.r.is_null() {
                // Unregister before freeing the boxed sender the
                // callback dereferences.
                (self.set_update_callback)(self.r, None, ptr::null_mut());
                (self.render_free)(self.r);
            }
            if !self.h.is_null() {
                (self.destroy)(self.h);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_buffer_becomes_image_without_copy() {
        let mut rgba = vec![10u8, 20, 30, 0, 40, 50, 60, 0, 70, 80, 90, 0];
        force_opaque(&mut rgba);
        assert_eq!(rgba, [10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255]);
        let ptr = rgba.as_ptr();
        let image = Frame { size: [3, 1], rgba }.into_image();
        assert_eq!(image.size, [3, 1]);
        assert_eq!(image.pixels.len(), 3);
        // Same allocation, reinterpreted: no per-frame copy.
        assert_eq!(image.pixels.as_ptr().cast::<u8>(), ptr);
        assert_eq!(image.pixels[0], egui::Color32::from_rgb(10, 20, 30));
        assert_eq!(image.pixels[2], egui::Color32::from_rgb(70, 80, 90));
    }

    #[test]
    fn renderer_tracks_window_aspect_with_aligned_rows() {
        for aspect in [16. / 9., 4. / 3., 2560. / 1080., 1920. / 1020., 9. / 16.] {
            let [w, h] = frame_size(1080, aspect);
            assert_eq!(w * 4 % 64, 0);
            assert!(w <= 3840 && h <= 1080);
            assert!((w as f32 / aspect - h as f32).abs() <= 0.51);
        }
        assert_eq!(frame_size(1080, 16. / 9.), [1920, 1080]);
    }

    // Opt-in native integration test. The input is a locally generated short clip.
    #[test]
    fn native_mpv_playback() {
        let Ok(path) = std::env::var("CCLOUD_PLAYER_TEST_FILE") else {
            return;
        };
        let mut prefs = Preferences::default();
        prefs.hardware = false;
        prefs.player_height = 360;
        let mut p = Player::start(path, 0.0, prefs, egui::Context::default());
        let until = Instant::now() + Duration::from_secs(12);
        let mut frame_ok = false;
        while Instant::now() < until {
            let s = p.snapshot();
            assert!(s.error.is_none(), "{:?}", s.error);
            if let Some(f) = p.frame() {
                assert_eq!(f.rgba.len(), f.size[0] * f.size[1] * 4);
                frame_ok |= f
                    .rgba
                    .chunks_exact(4)
                    .any(|p| p[0] > 50 || p[1] > 50 || p[2] > 50);
            }
            if s.ready && s.pos > 0.25 && frame_ok {
                break;
            }
            thread::sleep(Duration::from_millis(30));
        }
        assert!(frame_ok, "no nonblack decoded video frame");
        assert!(p.snapshot().ready, "file failed to load");
        p.send(Command::Pause(true));
        let until = Instant::now() + Duration::from_secs(3);
        while !p.snapshot().paused && Instant::now() < until {
            thread::sleep(Duration::from_millis(40));
        }
        assert!(p.snapshot().paused, "pause did not apply");
        p.resize(egui::vec2(2560., 1080.));
        let want = frame_size(360, 2560. / 1080.);
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(frame) = p.frame() {
                if frame.size == want {
                    assert_eq!(frame.rgba.len(), want[0] * want[1] * 4);
                    assert!(frame
                        .rgba
                        .chunks_exact(4)
                        .any(|p| p[0] > 50 || p[1] > 50 || p[2] > 50));
                    break;
                }
            }
            assert!(Instant::now() < until, "paused movie did not resize");
            thread::sleep(Duration::from_millis(20));
        }
        p.send(Command::Seek(2.0));
        let until = Instant::now() + Duration::from_secs(3);
        while (p.snapshot().pos - 2.0).abs() > 0.35 && Instant::now() < until {
            thread::sleep(Duration::from_millis(40));
        }
        assert!(
            (p.snapshot().pos - 2.0).abs() < 0.35,
            "seek position: {}",
            p.snapshot().pos
        );
    }
}

#[test]
fn subtitle_pixels_follow_color_changes() {
    let Ok(path) = std::env::var("CCLOUD_SUBTITLE_TEST_FILE") else {
        return;
    };
    let prefs = Preferences {
        subtitle_color: [255, 0, 0],
        player_height: 360,
        hardware: false,
        ..Default::default()
    };
    let player = Player::start(path.clone(), 0., prefs, egui::Context::default());
    let until = Instant::now() + Duration::from_secs(8);
    while !player.snapshot().ready {
        assert!(Instant::now() < until, "subtitle fixture failed to load");
        std::thread::sleep(Duration::from_millis(10));
    }
    player.send(Command::Subtitle(
        std::path::Path::new(&path)
            .with_extension("srt")
            .to_string_lossy()
            .to_string(),
    ));
    for (index, color) in [(0, "#FF0000"), (1, "#00FF00")] {
        if index > 0 {
            player.send(Command::Set("sub-color".into(), color.into()));
        }
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(frame) = player.frame() {
                let pixels = frame
                    .rgba
                    .chunks_exact(4)
                    .filter(|px| px[index] > 150 && px[1 - index] < 80 && px[2] < 80)
                    .count();
                if pixels > 15 {
                    break;
                }
            }
            assert!(
                Instant::now() < until,
                "no {color} pixels in decoded frame: {:?}",
                player.snapshot()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
