use crate::model::valid_url;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::{
    collections::{HashMap, VecDeque},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
enum State {
    Queued,
    Loading,
    Ready(TextureHandle),
    Failed(Instant),
}
pub struct Images {
    map: HashMap<String, State>,
    queue: VecDeque<String>,
    active: usize,
    tx: mpsc::Sender<(String, Option<ColorImage>)>,
    rx: mpsc::Receiver<(String, Option<ColorImage>)>,
    order: VecDeque<String>,
    client: reqwest::blocking::Client,
}
impl Images {
    pub fn new(client: reqwest::blocking::Client) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            map: HashMap::new(),
            queue: VecDeque::new(),
            active: 0,
            tx,
            rx,
            order: VecDeque::new(),
            client,
        }
    }
    pub fn texture(&mut self, url: &str) -> Option<TextureHandle> {
        if !valid_url(url) {
            return None;
        }
        if let Some(State::Ready(t)) = self.map.get(url) {
            return Some(t.clone());
        }
        let retry = match self.map.get(url) {
            None => true,
            Some(State::Failed(t)) => t.elapsed() > Duration::from_secs(60),
            _ => false,
        };
        if retry && self.queue.len() < 150 {
            self.map.insert(url.into(), State::Queued);
            self.queue.push_back(url.into());
        }
        None
    }
    pub fn tick(&mut self, ctx: &egui::Context) {
        while let Ok((url, img)) = self.rx.try_recv() {
            self.active = self.active.saturating_sub(1);
            if let Some(img) = img {
                let t = ctx.load_texture(&url, img, TextureOptions::LINEAR);
                self.map.insert(url.clone(), State::Ready(t));
                self.order.push_back(url);
            } else {
                self.map.insert(url, State::Failed(Instant::now()));
            }
        }
        while self.order.len() > 90 {
            if let Some(k) = self.order.pop_front() {
                self.map.remove(&k);
            }
        }
        while self.active < 6 {
            let Some(url) = self.queue.pop_front() else {
                break;
            };
            self.map.insert(url.clone(), State::Loading);
            self.active += 1;
            let client = self.client.clone();
            let tx = self.tx.clone();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let result = (|| {
                    use std::io::Read;
                    let response = client.get(&url).send().ok()?.error_for_status().ok()?;
                    if response.content_length().is_some_and(|n| n > 12_000_000) {
                        return None;
                    }
                    let mut b = Vec::new();
                    response.take(12_000_001).read_to_end(&mut b).ok()?;
                    if b.len() > 12_000_000 {
                        return None;
                    }
                    let img = image::load_from_memory(&b).ok()?;
                    let img = if img.width() > img.height() {
                        img.thumbnail(1440, 810)
                    } else {
                        img.thumbnail(420, 640)
                    }
                    .into_rgba8();
                    Some(ColorImage::from_rgba_unmultiplied(
                        [img.width() as usize, img.height() as usize],
                        img.as_raw(),
                    ))
                })();
                let _ = tx.send((url, result));
                ctx.request_repaint();
            });
        }
    }
}
#[cfg(test)]
impl Images {
    pub fn seed(&mut self, ctx: &egui::Context, url: &str, path: &std::path::Path) {
        if let Ok(img) = image::open(path) {
            let img = img.into_rgba8();
            let tex = ctx.load_texture(
                url,
                ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                ),
                TextureOptions::LINEAR,
            );
            self.map.insert(url.into(), State::Ready(tex));
        }
    }
}
