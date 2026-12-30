//! Keep the display and system awake while media is playing.
//!
//! libmpv renders into an egui texture (`vo=libmpv`), so mpv's own
//! screensaver inhibition never reaches the OS window. The guard is
//! therefore owned by the app, synced from playback state on the UI
//! thread, and released as soon as playback pauses or ends. It only
//! inhibits *idle* sleep: manual sleep and closing a laptop lid are
//! left to the operating system.

use std::time::{Duration, Instant};

/// How much idle sleep to inhibit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    /// Keep the system from idle-sleeping, but let the display turn
    /// off. Used for audio-only playback and minimized video.
    Idle,
    /// Keep both the display and the system awake for visible video.
    Display,
}

/// The playback facts the desired mode is derived from.
#[derive(Clone, Copy, Debug, Default)]
pub struct Playback {
    pub ready: bool,
    pub loading: bool,
    pub paused: bool,
    pub ended: bool,
    pub error: bool,
    pub has_video: bool,
    pub has_audio: bool,
    /// False only when the window is known to be minimized or fully
    /// occluded. Losing focus alone keeps the display awake, so a
    /// film on a second monitor stays lit.
    pub visible: bool,
}

/// Pure state-to-mode mapping, kept separate for testing.
pub fn desired(p: &Playback) -> Mode {
    if p.paused || p.ended || p.error || !(p.ready || p.loading) {
        return Mode::Off;
    }
    if p.has_video && p.visible {
        Mode::Display
    } else if p.has_audio {
        Mode::Idle
    } else {
        Mode::Off
    }
}

trait Backend {
    type Guard;
    fn acquire(&mut self, mode: Mode) -> Result<Self::Guard, String>;
}

/// RAII keep-awake guard synced to a desired [`Mode`].
///
/// Acquiring is idempotent: syncing the mode already held does
/// nothing, so episode/quality transitions that keep the desired
/// mode never drop and retake the OS request. A failed acquire is
/// retried at most every 30 seconds instead of every frame.
pub struct KeepAwake<B: Backend = PlatformBackend> {
    backend: B,
    held: Option<(Mode, B::Guard)>,
    failed: Option<(Mode, Instant)>,
}

impl KeepAwake {
    pub fn new() -> Self {
        Self::with_backend(PlatformBackend)
    }
}

impl Default for KeepAwake {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: Backend> KeepAwake<B> {
    fn with_backend(backend: B) -> Self {
        Self {
            backend,
            held: None,
            failed: None,
        }
    }

    pub fn sync(&mut self, mode: Mode) {
        self.sync_at(mode, Instant::now());
    }

    fn sync_at(&mut self, mode: Mode, now: Instant) {
        if self.held.as_ref().map(|(m, _)| *m) == Some(mode) {
            return;
        }
        // Release before acquiring a different mode so the OS never
        // sees two overlapping requests from this guard.
        self.held = None;
        if mode == Mode::Off {
            self.failed = None;
            return;
        }
        if let Some((failed_mode, at)) = self.failed {
            if failed_mode == mode && now.duration_since(at) < Duration::from_secs(30) {
                return;
            }
        }
        match self.backend.acquire(mode) {
            Ok(guard) => {
                self.held = Some((mode, guard));
                self.failed = None;
            }
            Err(_) => {
                // Playback continues without inhibition; a later
                // sync retries after the backoff above.
                self.failed = Some((mode, now));
            }
        }
    }

    #[cfg(test)]
    fn held_mode(&self) -> Mode {
        self.held.as_ref().map(|(m, _)| *m).unwrap_or(Mode::Off)
    }
}

pub struct PlatformBackend;

impl Backend for PlatformBackend {
    type Guard = platform::Guard;

    fn acquire(&mut self, mode: Mode) -> Result<Self::Guard, String> {
        platform::acquire(mode)
    }
}

#[cfg(windows)]
mod platform {
    use super::Mode;
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
    };

    pub struct Guard {
        previous: u32,
    }

    pub fn acquire(mode: Mode) -> Result<Guard, String> {
        let mut flags = ES_CONTINUOUS | ES_SYSTEM_REQUIRED;
        if mode == Mode::Display {
            flags |= ES_DISPLAY_REQUIRED;
        }
        // SAFETY: plain Win32 call with flag constants; it must run
        // on the thread that later releases it, which is the UI
        // thread owning the guard.
        let previous = unsafe { SetThreadExecutionState(flags) };
        if previous == 0 {
            return Err("SetThreadExecutionState failed".into());
        }
        Ok(Guard { previous })
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            let restore = if self.previous == 0 {
                ES_CONTINUOUS
            } else {
                self.previous
            };
            // SAFETY: restoring the execution state this thread had
            // before acquiring; ES_CONTINUOUS alone clears ours.
            unsafe { SetThreadExecutionState(restore) };
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::Mode;
    use libloading::Library;
    use std::ffi::{c_char, c_void, CString};

    type CfStringRef = *const c_void;
    type CfStringCreate =
        unsafe extern "C" fn(*const c_void, *const c_char, u32) -> CfStringRef;
    type CfRelease = unsafe extern "C" fn(CfStringRef);
    type AssertionCreate =
        unsafe extern "C" fn(CfStringRef, u32, CfStringRef, *mut u32) -> i32;
    type AssertionRelease = unsafe extern "C" fn(u32) -> i32;

    const UTF8: u32 = 0x0800_0100;
    const LEVEL_ON: u32 = 255; // kIOPMAssertionLevelOn

    pub struct Guard {
        // Keep the frameworks loaded while the function pointers
        // below may still be called from Drop.
        _libraries: Vec<Library>,
        release: AssertionRelease,
        ids: Vec<u32>,
    }

    fn symbol<T: Copy>(lib: &Library, name: &[u8]) -> Result<T, String> {
        // SAFETY: T is one of the function-pointer types above and
        // the symbol names are the documented IOKit/CoreFoundation
        // entry points with those signatures.
        unsafe { lib.get::<T>(name) }
            .map(|s| *s)
            .map_err(|e| e.to_string())
    }

    pub fn acquire(mode: Mode) -> Result<Guard, String> {
        // SAFETY: loading system frameworks by absolute path.
        let core_foundation = unsafe {
            Library::new(
                "/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation",
            )
        }
        .map_err(|e| e.to_string())?;
        // SAFETY: loading a system framework by absolute path.
        let iokit =
            unsafe { Library::new("/System/Library/Frameworks/IOKit.framework/IOKit") }
                .map_err(|e| e.to_string())?;
        let create_string: CfStringCreate =
            symbol(&core_foundation, b"CFStringCreateWithCString")?;
        let release_string: CfRelease = symbol(&core_foundation, b"CFRelease")?;
        let create: AssertionCreate = symbol(&iokit, b"IOPMAssertionCreateWithName")?;
        let release: AssertionRelease = symbol(&iokit, b"IOPMAssertionRelease")?;

        let mut types = vec!["PreventUserIdleSystemSleep"];
        if mode == Mode::Display {
            types.push("PreventUserIdleDisplaySleep");
        }
        let name = CString::new("CCloud video playback").expect("static name");
        let mut ids = Vec::new();
        for kind in types {
            let kind = CString::new(kind).expect("static assertion type");
            // SAFETY: both strings are NUL-terminated UTF-8; the
            // created CFStrings are released below on every path.
            let (kind_ref, name_ref) = unsafe {
                (
                    create_string(std::ptr::null(), kind.as_ptr(), UTF8),
                    create_string(std::ptr::null(), name.as_ptr(), UTF8),
                )
            };
            if kind_ref.is_null() || name_ref.is_null() {
                // SAFETY: releasing any CFString that was created.
                unsafe {
                    if !kind_ref.is_null() {
                        release_string(kind_ref);
                    }
                    if !name_ref.is_null() {
                        release_string(name_ref);
                    }
                    for id in ids {
                        release(id);
                    }
                }
                return Err("CFStringCreateWithCString failed".into());
            }
            let mut id = 0u32;
            // SAFETY: valid CFStrings and a writable assertion id.
            let result = unsafe { create(kind_ref, LEVEL_ON, name_ref, &mut id) };
            // SAFETY: the assertion copies what it needs; our
            // CFStrings are released exactly once.
            unsafe {
                release_string(kind_ref);
                release_string(name_ref);
            }
            if result != 0 {
                // SAFETY: releasing assertions taken so far.
                unsafe {
                    for taken in ids {
                        release(taken);
                    }
                }
                return Err(format!("IOPMAssertionCreateWithName failed: {result}"));
            }
            ids.push(id);
        }
        Ok(Guard {
            _libraries: vec![core_foundation, iokit],
            release,
            ids,
        })
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            for id in self.ids.drain(..).rev() {
                // SAFETY: ids came from IOPMAssertionCreateWithName
                // and are released exactly once here.
                unsafe { (self.release)(id) };
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::Mode;
    use libloading::Library;
    use std::ffi::{c_char, c_void, CString};
    use std::os::fd::FromRawFd;
    use std::sync::Arc;

    const BUS_SESSION: i32 = 0;
    const BUS_SYSTEM: i32 = 1;
    const TYPE_INVALID: i32 = 0;
    const TYPE_STRING: i32 = b's' as i32;
    const TYPE_UINT32: i32 = b'u' as i32;
    const TYPE_UNIX_FD: i32 = b'h' as i32;
    const TIMEOUT_MS: i32 = 2_000;

    #[repr(C)]
    struct DbusError {
        name: *const c_char,
        message: *const c_char,
        _padding: [usize; 6],
    }

    impl DbusError {
        fn new() -> Self {
            Self {
                name: std::ptr::null(),
                message: std::ptr::null(),
                _padding: [0; 6],
            }
        }
    }

    type ErrorInit = unsafe extern "C" fn(*mut DbusError);
    type ErrorFree = unsafe extern "C" fn(*mut DbusError);
    type ErrorIsSet = unsafe extern "C" fn(*const DbusError) -> i32;
    type BusGetPrivate = unsafe extern "C" fn(i32, *mut DbusError) -> *mut c_void;
    type ConnectionClose = unsafe extern "C" fn(*mut c_void);
    type ConnectionUnref = unsafe extern "C" fn(*mut c_void);
    type MessageNewMethodCall = unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const c_char,
        *const c_char,
    ) -> *mut c_void;
    type MessageAppendArgs = unsafe extern "C" fn(*mut c_void, i32, ...) -> i32;
    type SendWithReplyAndBlock =
        unsafe extern "C" fn(*mut c_void, *mut c_void, i32, *mut DbusError) -> *mut c_void;
    type MessageGetArgs =
        unsafe extern "C" fn(*mut c_void, *mut DbusError, i32, ...) -> i32;
    type MessageUnref = unsafe extern "C" fn(*mut c_void);

    struct Dbus {
        _lib: Library,
        error_init: ErrorInit,
        error_free: ErrorFree,
        error_is_set: ErrorIsSet,
        bus_get_private: BusGetPrivate,
        connection_close: ConnectionClose,
        connection_unref: ConnectionUnref,
        message_new_method_call: MessageNewMethodCall,
        message_append_args: MessageAppendArgs,
        send_with_reply_and_block: SendWithReplyAndBlock,
        message_get_args: MessageGetArgs,
        message_unref: MessageUnref,
    }

    fn symbol<T: Copy>(lib: &Library, name: &[u8]) -> Result<T, String> {
        // SAFETY: T is one of the libdbus function-pointer types
        // above and the names are its documented entry points.
        unsafe { lib.get::<T>(name) }
            .map(|s| *s)
            .map_err(|e| e.to_string())
    }

    impl Dbus {
        fn load() -> Result<Arc<Self>, String> {
            // SAFETY: loading the system D-Bus library by soname.
            let lib = unsafe { Library::new("libdbus-1.so.3") }
                .or_else(|_| unsafe { Library::new("libdbus-1.so") })
                .map_err(|e| e.to_string())?;
            Ok(Arc::new(Self {
                error_init: symbol(&lib, b"dbus_error_init")?,
                error_free: symbol(&lib, b"dbus_error_free")?,
                error_is_set: symbol(&lib, b"dbus_error_is_set")?,
                bus_get_private: symbol(&lib, b"dbus_bus_get_private")?,
                connection_close: symbol(&lib, b"dbus_connection_close")?,
                connection_unref: symbol(&lib, b"dbus_connection_unref")?,
                message_new_method_call: symbol(&lib, b"dbus_message_new_method_call")?,
                message_append_args: symbol(&lib, b"dbus_message_append_args")?,
                send_with_reply_and_block: symbol(
                    &lib,
                    b"dbus_connection_send_with_reply_and_block",
                )?,
                message_get_args: symbol(&lib, b"dbus_message_get_args")?,
                message_unref: symbol(&lib, b"dbus_message_unref")?,
                _lib: lib,
            }))
        }

        fn error_text(&self, error: &mut DbusError) -> String {
            // SAFETY: error was initialized by dbus_error_init; its
            // message, when set, is a NUL-terminated C string owned
            // by the error until dbus_error_free.
            let text = unsafe {
                if (self.error_is_set)(error) != 0 && !error.message.is_null() {
                    std::ffi::CStr::from_ptr(error.message)
                        .to_string_lossy()
                        .into_owned()
                } else {
                    "D-Bus call failed".into()
                }
            };
            // SAFETY: freeing an initialized error exactly once.
            unsafe { (self.error_free)(error) };
            text
        }

        fn connect(&self, bus: i32) -> Result<*mut c_void, String> {
            let mut error = DbusError::new();
            // SAFETY: initializing then using a stack DBusError.
            let conn = unsafe {
                (self.error_init)(&mut error);
                (self.bus_get_private)(bus, &mut error)
            };
            if conn.is_null() {
                return Err(self.error_text(&mut error));
            }
            // SAFETY: freeing an initialized error exactly once.
            unsafe { (self.error_free)(&mut error) };
            Ok(conn)
        }

        fn disconnect(&self, conn: *mut c_void) {
            if conn.is_null() {
                return;
            }
            // SAFETY: conn came from dbus_bus_get_private and is
            // closed/unreferenced exactly once by its owner.
            unsafe {
                (self.connection_close)(conn);
                (self.connection_unref)(conn);
            }
        }

        fn call(
            &self,
            conn: *mut c_void,
            dest: &str,
            path: &str,
            interface: &str,
            method: &str,
            append: impl FnOnce(&Self, *mut c_void) -> bool,
        ) -> Result<*mut c_void, String> {
            let dest = CString::new(dest).expect("static destination");
            let path = CString::new(path).expect("static path");
            let interface = CString::new(interface).expect("static interface");
            let method = CString::new(method).expect("static method");
            // SAFETY: all four strings are NUL-terminated.
            let message = unsafe {
                (self.message_new_method_call)(
                    dest.as_ptr(),
                    path.as_ptr(),
                    interface.as_ptr(),
                    method.as_ptr(),
                )
            };
            if message.is_null() {
                return Err("dbus_message_new_method_call failed".into());
            }
            if !append(self, message) {
                // SAFETY: message is ours and unreferenced once.
                unsafe { (self.message_unref)(message) };
                return Err("dbus_message_append_args failed".into());
            }
            let mut error = DbusError::new();
            // SAFETY: conn/message are live; the reply is ours to
            // unreference, and the error is initialized first.
            let reply = unsafe {
                (self.error_init)(&mut error);
                (self.send_with_reply_and_block)(conn, message, TIMEOUT_MS, &mut error)
            };
            // SAFETY: the request message is no longer needed.
            unsafe { (self.message_unref)(message) };
            if reply.is_null() {
                return Err(self.error_text(&mut error));
            }
            // SAFETY: freeing an initialized error exactly once.
            unsafe { (self.error_free)(&mut error) };
            Ok(reply)
        }

        fn reply_u32(&self, reply: *mut c_void) -> Result<u32, String> {
            let mut error = DbusError::new();
            let mut value = 0u32;
            // SAFETY: reply is live and value is a writable u32;
            // the variadic list matches the expected signature.
            let ok = unsafe {
                (self.error_init)(&mut error);
                (self.message_get_args)(
                    reply,
                    &mut error,
                    TYPE_UINT32,
                    &mut value,
                    TYPE_INVALID,
                )
            };
            // SAFETY: reply is ours and unreferenced once.
            unsafe { (self.message_unref)(reply) };
            if ok == 0 {
                return Err(self.error_text(&mut error));
            }
            // SAFETY: freeing an initialized error exactly once.
            unsafe { (self.error_free)(&mut error) };
            Ok(value)
        }

        fn reply_fd(&self, reply: *mut c_void) -> Result<std::fs::File, String> {
            let mut error = DbusError::new();
            let mut fd = -1i32;
            // SAFETY: reply is live and fd is a writable c_int;
            // the variadic list matches the expected signature.
            let ok = unsafe {
                (self.error_init)(&mut error);
                (self.message_get_args)(reply, &mut error, TYPE_UNIX_FD, &mut fd, TYPE_INVALID)
            };
            // SAFETY: reply is ours and unreferenced once.
            unsafe { (self.message_unref)(reply) };
            if ok == 0 || fd < 0 {
                return Err(self.error_text(&mut error));
            }
            // SAFETY: freeing an initialized error exactly once.
            unsafe { (self.error_free)(&mut error) };
            // SAFETY: logind handed us ownership of this fd; closing
            // it releases the inhibitor lock.
            Ok(unsafe { std::fs::File::from_raw_fd(fd) })
        }
    }

    #[derive(Clone, Copy)]
    struct SessionService {
        dest: &'static str,
        path: &'static str,
        interface: &'static str,
        gnome: bool,
    }

    // Freedesktop ScreenSaver first (KDE and most desktops, X11 and
    // Wayland), then GNOME SessionManager idle inhibit for GNOME /
    // Wayland sessions without the freedesktop name, then the older
    // PowerManagement inhibit (Xfce/KDE power managers).
    const SESSION_SERVICES: [SessionService; 3] = [
        SessionService {
            dest: "org.freedesktop.ScreenSaver",
            path: "/org/freedesktop/ScreenSaver",
            interface: "org.freedesktop.ScreenSaver",
            gnome: false,
        },
        SessionService {
            dest: "org.gnome.SessionManager",
            path: "/org/gnome/SessionManager",
            interface: "org.gnome.SessionManager",
            gnome: true,
        },
        SessionService {
            dest: "org.freedesktop.PowerManagement",
            path: "/org/freedesktop/PowerManagement/Inhibit",
            interface: "org.freedesktop.PowerManagement.Inhibit",
            gnome: false,
        },
    ];

    struct SessionInhibit {
        dbus: Arc<Dbus>,
        conn: *mut c_void,
        service: SessionService,
        cookie: u32,
    }

    impl SessionInhibit {
        fn acquire(dbus: &Arc<Dbus>) -> Result<Self, String> {
            let mut last = String::new();
            for service in SESSION_SERVICES {
                match Self::try_service(dbus, service) {
                    Ok(inhibit) => return Ok(inhibit),
                    Err(e) => last = e,
                }
            }
            Err(last)
        }

        fn try_service(dbus: &Arc<Dbus>, service: SessionService) -> Result<Self, String> {
            let conn = dbus.connect(BUS_SESSION)?;
            let app = CString::new("CCloud").expect("static app name");
            let reason = CString::new("Video playback").expect("static reason");
            let app_ptr = app.as_ptr();
            let reason_ptr = reason.as_ptr();
            let reply = dbus.call(
                conn,
                service.dest,
                service.path,
                service.interface,
                "Inhibit",
                |dbus, message| {
                    // SAFETY: argument pointers match the service
                    // signature: (s, s), or GNOME's (s, u, s, u)
                    // with idle flag 8 and no window id.
                    unsafe {
                        if service.gnome {
                            let xid = 0u32;
                            let flags = 8u32;
                            (dbus.message_append_args)(
                                message,
                                TYPE_STRING,
                                &app_ptr,
                                TYPE_UINT32,
                                &xid,
                                TYPE_STRING,
                                &reason_ptr,
                                TYPE_UINT32,
                                &flags,
                                TYPE_INVALID,
                            ) != 0
                        } else {
                            (dbus.message_append_args)(
                                message,
                                TYPE_STRING,
                                &app_ptr,
                                TYPE_STRING,
                                &reason_ptr,
                                TYPE_INVALID,
                            ) != 0
                        }
                    }
                },
            );
            let reply = match reply {
                Ok(reply) => reply,
                Err(e) => {
                    dbus.disconnect(conn);
                    return Err(e);
                }
            };
            match dbus.reply_u32(reply) {
                Ok(cookie) => Ok(Self {
                    dbus: Arc::clone(dbus),
                    conn,
                    service,
                    cookie,
                }),
                Err(e) => {
                    dbus.disconnect(conn);
                    Err(e)
                }
            }
        }
    }

    impl Drop for SessionInhibit {
        fn drop(&mut self) {
            let cookie = self.cookie;
            if let Ok(reply) = self.dbus.call(
                self.conn,
                self.service.dest,
                self.service.path,
                self.service.interface,
                "UnInhibit",
                |dbus, message| {
                    // SAFETY: signature is (u) for every service.
                    unsafe {
                        (dbus.message_append_args)(
                            message,
                            TYPE_UINT32,
                            &cookie,
                            TYPE_INVALID,
                        ) != 0
                    }
                },
            ) {
                // SAFETY: reply is ours and unreferenced once.
                unsafe { (self.dbus.message_unref)(reply) };
            }
            self.dbus.disconnect(self.conn);
        }
    }

    struct IdleInhibit {
        dbus: Arc<Dbus>,
        conn: *mut c_void,
        // Holding the logind fd holds the lock; dropping it
        // releases the idle inhibitor.
        _fd: std::fs::File,
    }

    impl IdleInhibit {
        fn acquire(dbus: &Arc<Dbus>) -> Result<Self, String> {
            let conn = dbus.connect(BUS_SYSTEM)?;
            let what = CString::new("idle").expect("static what");
            let who = CString::new("CCloud").expect("static who");
            let why = CString::new("Video playback").expect("static why");
            let mode = CString::new("block").expect("static mode");
            let (what, who, why, mode) = (what.as_ptr(), who.as_ptr(), why.as_ptr(), mode.as_ptr());
            let reply = dbus.call(
                conn,
                "org.freedesktop.login1",
                "/org/freedesktop/login1",
                "org.freedesktop.login1.Manager",
                "Inhibit",
                |dbus, message| {
                    // SAFETY: logind Inhibit signature is (s, s, s, s).
                    unsafe {
                        (dbus.message_append_args)(
                            message,
                            TYPE_STRING,
                            &what,
                            TYPE_STRING,
                            &who,
                            TYPE_STRING,
                            &why,
                            TYPE_STRING,
                            &mode,
                            TYPE_INVALID,
                        ) != 0
                    }
                },
            );
            let reply = match reply {
                Ok(reply) => reply,
                Err(e) => {
                    dbus.disconnect(conn);
                    return Err(e);
                }
            };
            match dbus.reply_fd(reply) {
                Ok(fd) => Ok(Self {
                    dbus: Arc::clone(dbus),
                    conn,
                    _fd: fd,
                }),
                Err(e) => {
                    dbus.disconnect(conn);
                    Err(e)
                }
            }
        }
    }

    impl Drop for IdleInhibit {
        fn drop(&mut self) {
            self.dbus.disconnect(self.conn);
        }
    }

    pub struct Guard {
        _session: Option<SessionInhibit>,
        _idle: Option<IdleInhibit>,
    }

    pub fn acquire(mode: Mode) -> Result<Guard, String> {
        let dbus = Dbus::load()?;
        let idle = IdleInhibit::acquire(&dbus);
        if mode == Mode::Idle {
            return idle.map(|idle| Guard {
                _session: None,
                _idle: Some(idle),
            });
        }
        let session = SessionInhibit::acquire(&dbus);
        match (session, idle) {
            (Ok(session), Ok(idle)) => Ok(Guard {
                _session: Some(session),
                _idle: Some(idle),
            }),
            // Either half alone still keeps the film watchable:
            // display inhibit without logind, or idle inhibit on a
            // desktop with no screensaver service.
            (Ok(session), Err(_)) => Ok(Guard {
                _session: Some(session),
                _idle: None,
            }),
            (Err(_), Ok(idle)) => Ok(Guard {
                _session: None,
                _idle: Some(idle),
            }),
            (Err(session), Err(idle)) => Err(format!("{session}; {idle}")),
        }
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::Mode;

    pub struct Guard;

    pub fn acquire(_mode: Mode) -> Result<Guard, String> {
        Err("keep-awake is not supported on this platform".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn playing() -> Playback {
        Playback {
            ready: true,
            loading: false,
            paused: false,
            ended: false,
            error: false,
            has_video: true,
            has_audio: true,
            visible: true,
        }
    }

    #[test]
    fn desired_mode_follows_playback_state() {
        assert_eq!(desired(&playing()), Mode::Display);

        // Buffering without a user pause keeps the display awake.
        let buffering = Playback {
            loading: true,
            ..playing()
        };
        assert_eq!(desired(&buffering), Mode::Display);
        let initial_load = Playback {
            ready: false,
            loading: true,
            ..playing()
        };
        assert_eq!(desired(&initial_load), Mode::Display);

        for off in [
            Playback {
                paused: true,
                ..playing()
            },
            Playback {
                ended: true,
                ..playing()
            },
            Playback {
                error: true,
                ..playing()
            },
            Playback {
                ready: false,
                loading: false,
                ..playing()
            },
        ] {
            assert_eq!(desired(&off), Mode::Off);
        }

        // Audio-only never holds the display, only idle sleep.
        let audio = Playback {
            has_video: false,
            ..playing()
        };
        assert_eq!(desired(&audio), Mode::Idle);

        // Minimized/occluded video releases the display but keeps
        // the system awake for its audio; without audio it is off.
        let minimized = Playback {
            visible: false,
            ..playing()
        };
        assert_eq!(desired(&minimized), Mode::Idle);
        let minimized_silent = Playback {
            visible: false,
            has_audio: false,
            ..playing()
        };
        assert_eq!(desired(&minimized_silent), Mode::Off);
    }

    #[derive(Default)]
    struct FakeBackend {
        acquires: Rc<Cell<usize>>,
        releases: Rc<Cell<usize>>,
        fail: bool,
    }

    struct FakeGuard(Rc<Cell<usize>>);

    impl Drop for FakeGuard {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    impl Backend for FakeBackend {
        type Guard = FakeGuard;

        fn acquire(&mut self, _mode: Mode) -> Result<Self::Guard, String> {
            self.acquires.set(self.acquires.get() + 1);
            if self.fail {
                Err("no inhibitor".into())
            } else {
                Ok(FakeGuard(Rc::clone(&self.releases)))
            }
        }
    }

    #[test]
    fn sync_acquires_and_releases_once_per_transition() {
        let backend = FakeBackend::default();
        let acquires = Rc::clone(&backend.acquires);
        let releases = Rc::clone(&backend.releases);
        let mut awake = KeepAwake::with_backend(backend);

        awake.sync(Mode::Display);
        awake.sync(Mode::Display);
        assert_eq!(awake.held_mode(), Mode::Display);
        assert_eq!(acquires.get(), 1);
        assert_eq!(releases.get(), 0);

        // Mode change releases the old guard before taking the new.
        awake.sync(Mode::Idle);
        assert_eq!(acquires.get(), 2);
        assert_eq!(releases.get(), 1);

        awake.sync(Mode::Off);
        awake.sync(Mode::Off);
        assert_eq!(awake.held_mode(), Mode::Off);
        assert_eq!(acquires.get(), 2);
        assert_eq!(releases.get(), 2);

        // Dropping the guard releases a held request.
        awake.sync(Mode::Display);
        drop(awake);
        assert_eq!(releases.get(), 3);
    }

    #[test]
    fn failed_acquire_backs_off_instead_of_retrying_every_frame() {
        let backend = FakeBackend {
            fail: true,
            ..Default::default()
        };
        let acquires = Rc::clone(&backend.acquires);
        let mut awake = KeepAwake::with_backend(backend);
        let start = Instant::now();

        awake.sync_at(Mode::Display, start);
        awake.sync_at(Mode::Display, start + Duration::from_secs(1));
        assert_eq!(awake.held_mode(), Mode::Off);
        assert_eq!(acquires.get(), 1);

        awake.sync_at(Mode::Display, start + Duration::from_secs(31));
        assert_eq!(acquires.get(), 2);

        // Toggling off clears the backoff for the next play.
        awake.sync_at(Mode::Off, start + Duration::from_secs(32));
        awake.sync_at(Mode::Display, start + Duration::from_secs(33));
        assert_eq!(acquires.get(), 3);
    }
}
