use crate::model::{valid_url, DownloadRecord};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Debug, Clone)]
pub enum Status {
    Queued,
    Running { bytes: u64, total: Option<u64> },
    Done(u64),
    Failed(String),
    Cancelled,
}
pub struct Job {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub path: PathBuf,
    pub status: Status,
    pub cancel: Arc<AtomicBool>,
}
struct Event(u64, Status);
pub struct Downloads {
    pub jobs: Vec<Job>,
    tx: mpsc::Sender<Event>,
    rx: mpsc::Receiver<Event>,
    next: u64,
}
impl Downloads {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            jobs: Vec::new(),
            tx,
            rx,
            next: 0,
        }
    }
    pub fn add(&mut self, title: String, url: String, path: PathBuf) -> Result<(), String> {
        if !valid_url(&url) {
            return Err("Only HTTP(S) direct media URLs are supported.".into());
        }
        if url::Url::parse(&url).ok().is_some_and(|u| {
            u.path().to_lowercase().ends_with(".m3u8") || u.path().to_lowercase().ends_with(".mpd")
        }) {
            return Err(
                "Playlist streams cannot be downloaded as a single file. Play them instead.".into(),
            );
        }
        if path.exists()
            || self.jobs.iter().any(|j| {
                j.path == path && matches!(j.status, Status::Queued | Status::Running { .. })
            })
        {
            return Err("Choose a new destination filename.".into());
        }
        self.next += 1;
        self.jobs.insert(
            0,
            Job {
                id: self.next,
                title,
                url,
                path,
                status: Status::Queued,
                cancel: Arc::new(AtomicBool::new(false)),
            },
        );
        Ok(())
    }
    pub fn tick(&mut self, ctx: &eframe::egui::Context) -> Vec<DownloadRecord> {
        let mut done = Vec::new();
        while let Ok(Event(id, status)) = self.rx.try_recv() {
            if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                if let Status::Done(size) = status {
                    done.push(DownloadRecord {
                        title: j.title.clone(),
                        path: j.path.clone(),
                        size,
                    });
                }
                j.status = status;
            }
        }
        let mut n = self
            .jobs
            .iter()
            .filter(|j| matches!(j.status, Status::Running { .. }))
            .count();
        for j in self.jobs.iter_mut().rev() {
            if n >= 2 {
                break;
            }
            if !matches!(j.status, Status::Queued) {
                continue;
            }
            if j.cancel.load(Ordering::Relaxed) {
                j.status = Status::Cancelled;
                continue;
            }
            j.status = Status::Running {
                bytes: 0,
                total: None,
            };
            n += 1;
            let (id, url, path, cancel, tx, ctx) = (
                j.id,
                j.url.clone(),
                j.path.clone(),
                j.cancel.clone(),
                self.tx.clone(),
                ctx.clone(),
            );
            thread::spawn(move || {
                let notify = |s| {
                    let _ = tx.send(Event(id, s));
                    ctx.request_repaint();
                };
                let temp = path.with_extension(format!(
                    "{}.{}.{}.ccloud-part",
                    path.extension().and_then(|s| s.to_str()).unwrap_or("media"),
                    std::process::id(),
                    id
                ));
                let mut created = false;
                let result = (|| -> Result<u64, String> {
                    let client = reqwest::blocking::Client::builder()
                        .connect_timeout(Duration::from_secs(15))
                        .timeout(Duration::from_secs(60 * 60 * 8))
                        .user_agent("CCloud-Rust/2.2.1")
                        .build()
                        .map_err(|e| e.to_string())?;
                    let mut resp = client
                        .get(url)
                        .send()
                        .and_then(|r| r.error_for_status())
                        .map_err(|_| "Download server did not respond".to_owned())?;
                    let total = resp.content_length();
                    let mut out = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&temp)
                        .map_err(|e| e.to_string())?;
                    created = true;
                    let mut buf = [0u8; 64 * 1024];
                    let mut bytes = 0;
                    let mut last = Instant::now();
                    loop {
                        if cancel.load(Ordering::Relaxed) {
                            return Err("Cancelled".into());
                        }
                        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
                        if n == 0 {
                            break;
                        }
                        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                        bytes += n as u64;
                        if last.elapsed() > Duration::from_millis(350) {
                            notify(Status::Running { bytes, total });
                            last = Instant::now();
                        }
                    }
                    if total.is_some_and(|t| t != bytes) {
                        return Err("Incomplete download".into());
                    }
                    out.sync_all().map_err(|e| e.to_string())?;
                    drop(out);
                    // hard_link is atomic and cannot overwrite an existing destination.
                    std::fs::hard_link(&temp, &path).map_err(|e| e.to_string())?;
                    Ok(bytes)
                })();
                if created {
                    let _ = std::fs::remove_file(&temp);
                }
                match result {
                    Ok(bytes) => {
                        let _ = std::fs::remove_file(&temp);
                        notify(Status::Done(bytes));
                    }
                    Err(e) => {
                        if cancel.load(Ordering::Relaxed) {
                            notify(Status::Cancelled);
                        } else {
                            notify(Status::Failed(e));
                        }
                    }
                }
            });
        }
        done
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_playlists() {
        let mut d = Downloads::new();
        assert!(d
            .add(
                "HLS".into(),
                "https://example.org/index.m3u8".into(),
                PathBuf::from("test.mp4")
            )
            .is_err());
    }
    #[test]
    fn local_http_download() {
        if std::env::var_os("CCLOUD_DOWNLOAD_TEST").is_none() {
            return;
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buf = [0; 1024];
            let _ = socket.read(&mut buf);
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nCCloud",
                )
                .unwrap();
        });
        let path = std::env::current_dir()
            .unwrap()
            .join(format!("download-test-{}.mp4", std::process::id()));
        let mut d = Downloads::new();
        d.add(
            "Local test".into(),
            format!("http://{addr}/test.mp4"),
            path.clone(),
        )
        .unwrap();
        let ctx = eframe::egui::Context::default();
        let until = Instant::now() + Duration::from_secs(10);
        let mut done = Vec::new();
        while Instant::now() < until {
            done.extend(d.tick(&ctx));
            if !done.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(done.len(), 1, "{:?}", d.jobs[0].status);
        assert_eq!(std::fs::read(&path).unwrap(), b"CCloud");
        let _ = std::fs::remove_file(&path);
        server.join().unwrap();
    }
}
