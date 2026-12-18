//! Two concurrent downloads. A job keeps its identity until completion/removal.
//! Only the UI thread publishes files or deletes partials, after the worker stops.
use crate::model::{valid_url, DownloadRecord};
use eframe::egui::Context;
use reqwest::{header as h, Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    future::{poll_fn, Future},
    io::{self, Write},
    path::{Path, PathBuf},
    pin::{pin, Pin},
    sync::mpsc,
    task::Poll,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::oneshot;

// The temporary file lives beside its destination. A same-directory move
// without replacement works on removable drives that lack hard links too.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn publish(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)?;
    Ok(())
}

#[cfg(windows)]
fn publish(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;
    fn wide(path: &Path) -> io::Result<Vec<u16>> {
        let mut units: Vec<_> = path.as_os_str().encode_wide().collect();
        if units.contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        units.push(0);
        Ok(units)
    }
    let (source, dest) = (wide(from)?, wide(to)?);
    // SAFETY: both UTF-16 buffers are NUL-terminated and live through the call.
    // MoveFileW fails if a file appeared at the destination during transfer.
    if unsafe { MoveFileW(source.as_ptr(), dest.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn publish(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)?;
    fs::remove_file(from)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    Invalid,
    Playlist,
    Duplicate,
    Exists,
    Network,
    Http(u16),
    BadRange,
    Incomplete,
    Disk(String),
}
impl From<io::Error> for Problem {
    fn from(err: io::Error) -> Self {
        Self::Disk(err.to_string())
    }
}
impl Problem {
    pub fn message(&self, fa: bool) -> String {
        let t = |a, b| if fa { a } else { b };
        match self {
            Self::Invalid => t("لینک مستقیم معتبر نیست", "Invalid direct link"),
            Self::Playlist => t(
                "این منبع فقط برای پخش آنلاین است",
                "This source is for streaming only",
            ),
            Self::Duplicate => t("این دانلود در فهرست شماست", "Already in your downloads"),
            Self::Exists => t(
                "فایل دیگری با این نام وجود دارد",
                "Destination already exists",
            ),
            Self::Network => t("ارتباط با سرور برقرار نشد", "Server connection failed"),
            Self::Http(code) => return format!("{} · HTTP {code}", t("خطای سرور", "Server error")),
            Self::BadRange => t(
                "سرور محدودهٔ نادرست فرستاد",
                "Invalid byte range from server",
            ),
            Self::Incomplete => t("دریافت فایل ناتمام ماند", "Incomplete transfer"),
            Self::Disk(s) => return format!("{} · {s}", t("خطای فایل", "File error")),
        }
        .to_owned()
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pending {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub path: PathBuf,
    pub quality: String,
    pub total: Option<u64>,
    pub validator: Option<String>,
}
impl Pending {
    fn part(&self) -> PathBuf {
        self.path
            .with_file_name(format!(".ccloud-{:016x}.ccloud-part", self.id))
    }
    fn length(&self) -> Result<u64, Problem> {
        match fs::symlink_metadata(self.part()) {
            Ok(m) if m.is_file() => Ok(m.len()),
            Ok(_) => Err(Problem::Exists),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
            Err(e) => Err(e.into()),
        }
    }
    fn discard(&self) -> Result<(), Problem> {
        match fs::remove_file(self.part()) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Queued,
    Running,
    Pausing,
    Paused,
    Removing,
    Failed(Problem),
}
impl Status {
    pub fn active(&self) -> bool {
        matches!(self, Self::Running | Self::Pausing | Self::Removing)
    }
    pub fn can_pause(&self) -> bool {
        matches!(self, Self::Running | Self::Queued)
    }
    pub fn can_resume(&self) -> bool {
        matches!(self, Self::Paused | Self::Failed(_))
    }
}
pub struct Job {
    pub item: Pending,
    pub bytes: u64,
    pub speed: f64,
    pub status: Status,
    stop: Option<oneshot::Sender<()>>,
}
impl Job {
    pub(crate) fn new(item: Pending, status: Status) -> Self {
        let bytes = item.length().unwrap_or_default();
        Self {
            item,
            bytes,
            speed: 0.,
            status,
            stop: None,
        }
    }
    fn stop(&mut self, state: Status) {
        self.status = state;
        self.speed = 0.;
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
    }
}
enum Event {
    Headers {
        offset: u64,
        total: Option<u64>,
        validator: Option<String>,
    },
    Progress(u64, f64),
    End(Result<Option<u64>, Problem>),
}
#[derive(Default)]
pub struct Updates {
    pub completed: Vec<DownloadRecord>,
    pub paused: Option<String>,
    pub failed: Option<String>,
    pub removed: Option<String>,
    pub changed: bool,
}
pub struct Downloads {
    pub jobs: Vec<Job>,
    tx: mpsc::Sender<(u64, Event)>,
    rx: mpsc::Receiver<(u64, Event)>,
    next: u64,
}
fn same_path(a: &Path, b: &Path) -> bool {
    a == b
        || (cfg!(windows)
            && a.to_string_lossy()
                .eq_ignore_ascii_case(&b.to_string_lossy()))
}
fn validate(url: &str) -> Result<(), Problem> {
    if !valid_url(url) {
        return Err(Problem::Invalid);
    }
    let u = url::Url::parse(url).map_err(|_| Problem::Invalid)?;
    let path = u.path().to_ascii_lowercase();
    if path.ends_with(".mpd") || path.ends_with(".m3u8") {
        return Err(Problem::Playlist);
    }
    Ok(())
}
impl Downloads {
    pub fn restore(items: &[Pending]) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut jobs: Vec<Job> = Vec::new();
        for item in items {
            if item.id == 0
                || item.path.file_name().is_none()
                || validate(&item.url).is_err()
                || jobs
                    .iter()
                    .any(|j| j.item.id == item.id || same_path(&j.item.path, &item.path))
            {
                continue;
            }
            jobs.push(Job::new(item.clone(), Status::Paused));
        }
        let next = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        Self { jobs, tx, rx, next }
    }
    pub fn pending(&self) -> Vec<Pending> {
        self.jobs.iter().map(|j| j.item.clone()).collect()
    }
    pub fn add(
        &mut self,
        title: String,
        url: String,
        path: PathBuf,
        quality: String,
    ) -> Result<(), Problem> {
        validate(&url)?;
        if path.file_name().is_none() || path.try_exists()? {
            return Err(Problem::Exists);
        }
        if self
            .jobs
            .iter()
            .any(|j| same_path(&j.item.path, &path) || j.item.url == url)
        {
            return Err(Problem::Duplicate);
        }
        let mut item = Pending {
            title,
            url,
            path,
            quality,
            ..Default::default()
        };
        loop {
            self.next = self.next.wrapping_add(1).max(1);
            item.id = self.next;
            if !self.jobs.iter().any(|j| j.item.id == item.id) && !item.part().try_exists()? {
                break;
            }
        }
        self.jobs.insert(0, Job::new(item, Status::Queued));
        Ok(())
    }
    pub fn pause(&mut self, id: Option<u64>) {
        for j in &mut self.jobs {
            if id.is_some_and(|id| j.item.id != id) {
                continue;
            }
            match j.status {
                Status::Queued => j.status = Status::Paused,
                Status::Running => j.stop(Status::Pausing),
                _ => {}
            }
        }
    }
    pub fn resume(&mut self, id: Option<u64>) {
        for j in &mut self.jobs {
            if id.is_some_and(|id| j.item.id != id) || !j.status.can_resume() {
                continue;
            }
            j.status = Status::Queued;
            j.speed = 0.;
        }
    }
    // Return the title only when deletion has finished. An in-flight job
    // remains reserved until its worker has dropped the open file.
    pub fn remove(&mut self, id: u64) -> Result<Option<String>, Problem> {
        let Some(i) = self.jobs.iter().position(|j| j.item.id == id) else {
            return Ok(None);
        };
        let j = &mut self.jobs[i];
        if j.status.active() {
            j.stop(Status::Removing);
            return Ok(None);
        }
        j.item.discard()?;
        Ok(Some(self.jobs.remove(i).item.title))
    }
    pub fn tick(&mut self, ctx: &Context) -> Updates {
        let mut out = Updates::default();
        while let Ok((id, event)) = self.rx.try_recv() {
            let Some(i) = self.jobs.iter().position(|j| j.item.id == id) else {
                continue;
            };
            let job = &mut self.jobs[i];
            match event {
                Event::Headers {
                    offset,
                    total,
                    validator,
                } => {
                    job.bytes = offset;
                    job.item.total = total;
                    job.item.validator = validator;
                    out.changed = true;
                }
                Event::Progress(bytes, speed) => {
                    job.bytes = bytes;
                    if job.status == Status::Running {
                        job.speed = speed;
                    }
                }
                Event::End(res) => {
                    job.stop = None;
                    job.speed = 0.;
                    out.changed = true;
                    let item = &job.item;
                    let result = if job.status == Status::Removing {
                        item.discard().map(|_| {
                            out.removed = Some(item.title.clone());
                        })
                    } else if job.status == Status::Pausing || matches!(res, Ok(None)) {
                        job.bytes = item.length().unwrap_or(job.bytes);
                        job.status = Status::Paused;
                        out.paused = Some(item.title.clone());
                        continue;
                    } else {
                        res.and_then(|size| {
                            let size = size.ok_or(Problem::Incomplete)?;
                            if item.length()? != size || size == 0 {
                                return Err(Problem::Incomplete);
                            }
                            // Publish atomically. Never overwrite another program's file.
                            publish(&item.part(), &item.path)?;
                            out.completed.push(DownloadRecord {
                                title: item.title.clone(),
                                quality: item.quality.clone(),
                                path: item.path.clone(),
                                size,
                            });
                            Ok(())
                        })
                    };
                    if let Err(e) = result {
                        job.bytes = item.length().unwrap_or(job.bytes);
                        out.failed = Some(item.title.clone());
                        job.status = Status::Failed(e);
                    } else {
                        self.jobs.remove(i);
                    }
                }
            }
        }
        let mut active = self.jobs.iter().filter(|j| j.status.active()).count();
        for job in self.jobs.iter_mut().rev() {
            if active >= 2 {
                break;
            }
            if job.status != Status::Queued {
                continue;
            }
            let (tx_stop, rx_stop) = oneshot::channel();
            job.stop = Some(tx_stop);
            job.status = Status::Running;
            active += 1;
            let (item, tx, ctx) = (job.item.clone(), self.tx.clone(), ctx.clone());
            thread::spawn(move || {
                let emit = |event| {
                    let _ = tx.send((item.id, event));
                    ctx.request_repaint();
                };
                let result = run(&item, rx_stop, &emit);
                emit(Event::End(result));
            });
        }
        out
    }
}

// Dropping the transfer future interrupts DNS, header waits and stalled reads.
// A bounded number of worker threads own the files, keeping I/O off egui.
fn run(
    item: &Pending,
    mut stop: oneshot::Receiver<()>,
    emit: &impl Fn(Event),
) -> Result<Option<u64>, Problem> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async {
        let mut work = pin!(transfer(item, emit));
        poll_fn(|cx| {
            if Pin::new(&mut stop).poll(cx).is_ready() {
                return Poll::Ready(Ok(None));
            }
            work.as_mut().poll(cx).map(|result| result.map(Some))
        })
        .await
    })
}

fn range_total(value: &str, start: u64, body: Option<u64>) -> Result<u64, Problem> {
    let bad = || Problem::BadRange;
    let (interval, total) = value
        .strip_prefix("bytes ")
        .and_then(|s| s.split_once('/'))
        .ok_or_else(bad)?;
    let (a, b) = interval.split_once('-').ok_or_else(bad)?;
    let number = |s: &str| s.parse::<u64>().map_err(|_| bad());
    let (a, b, total) = (number(a)?, number(b)?, number(total)?);
    if a != start
        || b < a
        || b.checked_add(1) != Some(total)
        || body.is_some_and(|n| n != total - start)
    {
        return Err(bad());
    }
    Ok(total)
}
async fn transfer(item: &Pending, emit: &impl Fn(Event)) -> Result<u64, Problem> {
    if item.path.try_exists()? {
        return Err(Problem::Exists);
    }
    let mut offset = item.length()?;
    if item.total == Some(offset) && offset > 0 {
        return Ok(offset);
    }
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(45))
        .user_agent("CCloud-Rust/2.2.4")
        .build()
        .map_err(|_| Problem::Network)?;
    let request = || client.get(&item.url).header(h::ACCEPT_ENCODING, "identity");
    let mut get = request();
    if offset > 0 {
        get = get.header(h::RANGE, format!("bytes={offset}-"));
        if let Some(tag) = &item.validator {
            get = get.header(h::IF_RANGE, tag);
        }
    }
    let mut resp = get.send().await.map_err(|_| Problem::Network)?;
    // Retry once without a byte range if a server refuses it or the file
    // changed. Do not truncate the partial until we have a usable response.
    let (total, validator) = match check_response(item, &resp, offset) {
        Err(Problem::BadRange | Problem::Http(412 | 416)) if offset > 0 => {
            drop(resp);
            resp = request().send().await.map_err(|_| Problem::Network)?;
            offset = 0;
            check_response(item, &resp, 0)?
        }
        other => other?,
    };
    if resp.status() == StatusCode::OK {
        offset = 0;
    }
    let mut file = if offset == 0 {
        item.discard()?;
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(item.part())?
    } else {
        let f = OpenOptions::new().append(true).open(item.part())?;
        if f.metadata()?.len() != offset {
            return Err(Problem::BadRange);
        }
        f
    };
    emit(Event::Headers {
        offset,
        total,
        validator,
    });
    let mut bytes = offset;
    let mut prev = bytes;
    let mut last = Instant::now();
    let mut speed = 0.;
    while let Some(chunk) = resp.chunk().await.map_err(|_| Problem::Incomplete)? {
        let end = bytes
            .checked_add(chunk.len() as u64)
            .ok_or(Problem::Incomplete)?;
        if total.is_some_and(|n| end > n) {
            return Err(Problem::Incomplete);
        }
        file.write_all(&chunk)?;
        bytes = end;
        let dt = last.elapsed().as_secs_f64();
        if dt >= 0.25 {
            let bps = (bytes - prev) as f64 / dt;
            speed = if speed < 1. {
                bps
            } else {
                speed * 0.65 + bps * 0.35
            };
            emit(Event::Progress(bytes, speed));
            prev = bytes;
            last = Instant::now();
        }
    }
    if bytes == 0 || total.is_some_and(|n| n != bytes) {
        return Err(Problem::Incomplete);
    }
    file.sync_all()?;
    Ok(bytes)
}

fn check_response(
    item: &Pending,
    resp: &reqwest::Response,
    offset: u64,
) -> Result<(Option<u64>, Option<String>), Problem> {
    let headers = resp.headers();
    let value = |name: h::HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
    let validator = value(h::ETAG)
        .filter(|s| s.starts_with('"'))
        .or_else(|| value(h::LAST_MODIFIED))
        .map(str::to_owned);
    let total = match resp.status() {
        StatusCode::PARTIAL_CONTENT => {
            let total = range_total(
                value(h::CONTENT_RANGE).ok_or(Problem::BadRange)?,
                offset,
                resp.content_length(),
            )?;
            if offset > 0
                && (item.total.is_some_and(|n| n != total)
                    || matches!((&item.validator,&validator),(Some(a),Some(b)) if a!=b))
            {
                return Err(Problem::BadRange);
            }
            Some(total)
        }
        StatusCode::OK => resp.content_length(),
        status => return Err(Problem::Http(status.as_u16())),
    };
    let mime = value(h::CONTENT_TYPE)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if mime.contains("mpegurl") || mime.contains("dash+xml") {
        return Err(Problem::Playlist);
    }
    if mime.starts_with("text/html") || mime.starts_with("application/json") || total == Some(0) {
        return Err(Problem::Invalid);
    }
    let validator = validator.or_else(|| {
        if offset > 0 && resp.status() == StatusCode::PARTIAL_CONTENT {
            item.validator.clone()
        } else {
            None
        }
    });
    Ok((total, validator))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::{TcpListener, TcpStream},
    };
    fn make(listener: &TcpListener, name: &str) -> (Downloads, PathBuf) {
        let path = std::env::current_dir()
            .unwrap()
            .join(format!("download-test-{}-{name}.mp4", std::process::id()));
        let mut d = Downloads::restore(&[]);
        d.add(
            name.into(),
            format!("http://{}/movie", listener.local_addr().unwrap()),
            path.clone(),
            "1080p".into(),
        )
        .unwrap();
        (d, path)
    }
    fn request(listener: &TcpListener) -> (TcpStream, String) {
        let (s, _) = listener.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let request = BufReader::new(&s)
            .lines()
            .map(|line| line.unwrap())
            .take_while(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        (s, request.to_lowercase())
    }
    fn wait(d: &mut Downloads, mut check: impl FnMut(&Downloads, &Updates) -> bool) -> Updates {
        let ctx = Context::default();
        let start = Instant::now();
        loop {
            let update = d.tick(&ctx);
            if check(d, &update) {
                return update;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "timeout: {:?}",
                d.jobs.first().map(|j| &j.status)
            );
            thread::sleep(Duration::from_millis(8));
        }
    }
    #[test]
    fn publication_never_overwrites_a_new_destination() {
        let root = std::env::current_dir().unwrap();
        let a = root.join(format!("transfer-{}.tmp", std::process::id()));
        let b = root.join(format!("transfer-{}.mkv", std::process::id()));
        fs::File::create_new(&a).unwrap().write_all(b"new").unwrap();
        fs::File::create_new(&b).unwrap().write_all(b"old").unwrap();
        assert!(publish(&a, &b).is_err());
        assert_eq!(fs::read(&b).unwrap(), b"old");
        fs::remove_file(&b).unwrap();
        publish(&a, &b).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read(&b).unwrap(), b"new");
        fs::remove_file(b).unwrap();
    }
    #[test]
    fn rejects_playlists_and_bad_ranges() {
        assert_eq!(
            validate("https://example.org/a.m3u8?x=1"),
            Err(Problem::Playlist)
        );
        assert_eq!(range_total("bytes 5-9/10", 5, Some(5)), Ok(10));
        for v in [
            "bytes 0-9/10",
            "bytes 6-9/10",
            "bytes 5-8/10",
            "bytes 5-3/4",
            "bytes 5-9/*",
        ] {
            assert!(range_total(v, 5, Some(5)).is_err());
        }
    }
    #[test]
    fn queued_pause_and_delete_are_in_place() {
        let mut d = Downloads::restore(&[]);
        let path = PathBuf::from("download-test-queued.mp4");
        let u = "https://example.org/file.mp4";
        d.add("Test".into(), u.into(), path.clone(), String::new())
            .unwrap();
        d.pause(None);
        assert!(d.add("Test".into(), u.into(), path, String::new()).is_err());
        assert_eq!(d.jobs[0].status, Status::Paused);
        d.resume(None);
        assert_eq!(d.jobs.len(), 1);
        assert_eq!(d.jobs[0].status, Status::Queued);
        d.remove(d.jobs[0].item.id).unwrap();
        assert!(d.jobs.is_empty());
    }
    #[test]
    fn local_http_download() {
        if std::env::var_os("CCLOUD_DOWNLOAD_TEST").is_none() {
            return;
        }
        for range in [true, false] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let (mut d, path) = make(&listener, if range { "range" } else { "fallback" });
            let server = thread::spawn(move || {
                let (mut first, _) = request(&listener);
                first.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nHello").unwrap();
                // Leave the first reply stalled. Pausing must still release its worker.
                let (mut second, headers) = request(&listener);
                assert!(headers.contains("range: bytes=5-"), "{headers}");
                assert!(headers.contains("if-range: \"v1\""));
                let msg: &[u8] = if range {
                    b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nWorld"
                } else {
                    b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nNewContent"
                };
                second.write_all(msg).unwrap();
            });
            let partial = d.jobs[0].item.part();
            wait(&mut d, |d, _| d.jobs[0].item.length() == Ok(5));
            let id = d.jobs[0].item.id;
            d.pause(Some(id));
            wait(&mut d, |d, _| d.jobs[0].status == Status::Paused);
            assert!(!path.exists());
            let saved = serde_json::to_string(&d.pending()).unwrap();
            let mut resumed =
                Downloads::restore(&serde_json::from_str::<Vec<Pending>>(&saved).unwrap());
            assert_eq!(resumed.jobs[0].bytes, 5);
            resumed.resume(Some(id));
            let done = wait(&mut resumed, |_, update| !update.completed.is_empty());
            assert_eq!(done.completed[0].size, 10);
            assert!(resumed.jobs.is_empty() && !partial.exists());
            assert_eq!(
                &fs::read(&path).unwrap(),
                if range { b"HelloWorld" } else { b"NewContent" }
            );
            fs::remove_file(path).unwrap();
            server.join().unwrap();
        }
    }
    #[test]
    fn rejected_resume_is_retried_without_range() {
        if std::env::var_os("CCLOUD_DOWNLOAD_TEST").is_none() {
            return;
        }
        for reply in [
            "416 Range Not Satisfiable\r\nContent-Range: bytes */4",
            "412 Precondition Failed",
            "206 Partial Content\r\nContent-Range: bytes 0-3/4",
            "206 Partial Content\r\nContent-Range: bytes 5-8/9\r\nETag: \"changed\"",
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let (mut d, path) = make(&listener, "rejected-range");
            let part = d.jobs[0].item.part();
            fs::File::create_new(&part)
                .unwrap()
                .write_all(b"stale")
                .unwrap();
            d.jobs[0].item.validator = Some("\"original\"".to_string());
            let server = thread::spawn(move || {
                let (mut first, headers) = request(&listener);
                assert!(headers.contains("range: bytes=5-"));
                write!(
                    first,
                    "HTTP/1.1 {reply}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nskip"
                )
                .unwrap();
                drop(first);
                let (mut next, headers) = request(&listener);
                assert!(!headers.contains("range:"));
                next.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfile",
                )
                .unwrap();
            });
            wait(&mut d, |_, update| !update.completed.is_empty());
            assert_eq!(fs::read(&path).unwrap(), b"file");
            assert!(!part.exists());
            fs::remove_file(path).unwrap();
            server.join().unwrap();
        }
    }
    #[test]
    fn active_delete_stops_io_and_leaves_existing_file_alone() {
        if std::env::var_os("CCLOUD_DOWNLOAD_TEST").is_none() {
            return;
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let (mut d, path) = make(&listener, "remove");
        let server = thread::spawn(move || {
            let (mut s, _) = request(&listener);
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 30\r\n\r\nstart")
                .unwrap();
            s
        });
        let partial = d.jobs[0].item.part();
        wait(&mut d, |d, _| d.jobs[0].item.length() == Ok(5));
        fs::write(&path, b"existing").unwrap();
        d.remove(d.jobs[0].item.id).unwrap();
        wait(&mut d, |d, _| d.jobs.is_empty());
        assert!(!partial.exists());
        assert_eq!(fs::read(&path).unwrap(), b"existing");
        fs::remove_file(path).unwrap();
        drop(server.join().unwrap());
    }
}
