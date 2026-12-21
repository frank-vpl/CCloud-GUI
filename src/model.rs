use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// The catalog explicitly sends null for missing episode descriptions and
// sometimes for the sources array. serde(default) only handles absent keys.
fn text_or_empty<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => Ok(s),
        serde_json::Value::Number(n) => Ok(n.to_string()),
        _ => Ok(String::new()),
    }
}

fn url_or_empty<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(web_url(&text_or_empty(d)?))
}

// Decode nested records independently so a malformed source cannot discard
// the enclosing episode or an entire season.
fn records<'de, T: serde::de::DeserializeOwned, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    let entries = Option::<Vec<serde_json::Value>>::deserialize(d)?.unwrap_or_default();
    Ok(entries
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Genre {
    pub id: i64,
    #[serde(deserialize_with = "text_or_empty")]
    pub title: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Country {
    pub id: i64,
    #[serde(deserialize_with = "text_or_empty")]
    pub title: String,
    #[serde(deserialize_with = "text_or_empty")]
    pub image: String,
}
impl Country {
    /// Hide Iran only in the country browser, including common Persian/English spellings.
    pub fn visible(&self) -> bool {
        let s: String = self
            .title
            .to_lowercase()
            .chars()
            .filter(|c| {
                !c.is_whitespace()
                    && !matches!(
                        c,
                        '\u{200c}'
                            | '\u{200f}'
                            | '\u{200e}'
                            | '\u{0640}'
                            | '\u{0650}'
                            | '\u{064e}'
                            | '\u{064f}'
                    )
            })
            .collect();
        !matches!(
            s.as_str(),
            "iran"
                | "ایران"
                | "ايران"
                | "ایراناسلامی"
                | "جمهوریاسلامیایران"
                | "islamicrepublicofiran"
                | "iran,islamicrepublicof"
                | "iran(islamicrepublicof)"
        )
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub id: i64,
    #[serde(deserialize_with = "text_or_empty")]
    pub quality: String,
    #[serde(rename = "type")]
    #[serde(deserialize_with = "text_or_empty")]
    pub kind: String,
    #[serde(deserialize_with = "url_or_empty")]
    pub url: String,
}
impl Source {
    pub fn label(&self) -> String {
        format!(
            "{}   {}",
            if self.quality.is_empty() {
                "Auto"
            } else {
                &self.quality
            },
            self.kind.to_uppercase()
        )
        .trim()
        .to_string()
    }
    pub fn valid(&self) -> bool {
        valid_url(&self.url)
    }
}
fn is_arabic_letter(c: char) -> bool {
    c.is_alphabetic()
        && matches!(
            c as u32,
            0x0600..=0x06FF
                | 0x0750..=0x077F
                | 0x0870..=0x089F
                | 0x08A0..=0x08FF
                | 0xFB50..=0xFDFF
                | 0xFE70..=0xFEFF
        )
}
fn is_latin_letter(c: char) -> bool {
    c.is_alphabetic()
        && matches!(
            c as u32,
            0x0041..=0x005A
                | 0x0061..=0x007A
                | 0x00C0..=0x00D6
                | 0x00D8..=0x00F6
                | 0x00F8..=0x024F
                | 0x1E00..=0x1EFF
                | 0x2C60..=0x2C7F
                | 0xA720..=0xA7FF
                | 0xAB30..=0xAB6F
                | 0xFB00..=0xFB06
                | 0xFF21..=0xFF3A
                | 0xFF41..=0xFF5A
        )
}
// Some CDN file names contain characters that must be percent-encoded in a
// URL path (for example "[01]episode.mkv"); encode them so links stay usable.
pub fn web_url(s: &str) -> String {
    s.replace('[', "%5B")
        .replace(']', "%5D")
        .replace('{', "%7B")
        .replace('}', "%7D")
        .replace('|', "%7C")
        .replace('^', "%5E")
        .replace('`', "%60")
        .replace(' ', "%20")
}
pub fn valid_url(s: &str) -> bool {
    url::Url::parse(&web_url(s)).is_ok_and(|u| {
        matches!(u.scheme(), "https" | "http")
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Media {
    pub id: i64,
    #[serde(rename = "type")]
    #[serde(deserialize_with = "text_or_empty")]
    pub kind: String,
    #[serde(deserialize_with = "text_or_empty")]
    pub title: String,
    #[serde(deserialize_with = "text_or_empty")]
    pub description: String,
    pub year: i32,
    pub imdb: f32,
    pub rating: f32,
    pub duration: Option<String>,
    pub image: Option<String>,
    pub cover: Option<String>,
    #[serde(deserialize_with = "records")]
    pub genres: Vec<Genre>,
    #[serde(deserialize_with = "records")]
    pub sources: Vec<Source>,
    #[serde(rename = "country", alias = "countries")]
    #[serde(deserialize_with = "records")]
    pub countries: Vec<Country>,
}
impl Media {
    /// Hide entries titled only in Persian/Arabic script with no Latin name.
    pub fn visible(&self) -> bool {
        let mut arabic = false;
        let mut latin = false;
        for c in self.title.chars() {
            arabic |= is_arabic_letter(c);
            latin |= is_latin_letter(c);
        }
        !arabic || latin
    }
    pub fn key(&self) -> String {
        format!("{}:{}", self.kind, self.id)
    }
    pub fn series(&self) -> bool {
        matches!(self.kind.as_str(), "serie" | "series")
    }
    pub fn poster(&self) -> &str {
        self.image.as_deref().unwrap_or("")
    }
    pub fn backdrop(&self) -> &str {
        self.cover
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(self.poster())
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Season {
    pub id: i64,
    #[serde(deserialize_with = "text_or_empty")]
    pub title: String,
    #[serde(deserialize_with = "records")]
    pub episodes: Vec<Episode>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Episode {
    pub id: i64,
    #[serde(deserialize_with = "text_or_empty")]
    pub title: String,
    #[serde(deserialize_with = "text_or_empty")]
    pub description: String,
    pub duration: Option<String>,
    pub image: Option<String>,
    #[serde(deserialize_with = "records")]
    pub sources: Vec<Source>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Latest,
    Year,
    Imdb,
}
impl Sort {
    pub fn api(self) -> &'static str {
        match self {
            Self::Latest => "created",
            Self::Year => "year",
            Self::Imdb => "imdb",
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayItem {
    pub key: String,
    pub title: String,
    pub media: Option<Media>,
    pub sources: Vec<Source>,
    pub source_index: usize,
    pub local: Option<PathBuf>,
}
impl PlayItem {
    pub fn location(&self) -> Option<String> {
        self.local
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .or_else(|| {
                self.sources
                    .get(self.source_index)
                    .filter(|s| s.valid())
                    .map(|s| s.url.clone())
            })
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Resume {
    pub item: PlayItem,
    pub seconds: f64,
    pub duration: f64,
    pub updated: u64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadRecord {
    pub quality: String,
    pub title: String,
    pub path: PathBuf,
    pub size: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: Theme,
    pub persian: bool,
    pub volume: f64,
    pub speed: f64,
    pub player_height: u32,
    pub fullscreen_on_play: bool,
    pub subtitle_color: [u8; 3],
    pub subtitle_scale: f64,
    pub hardware: bool,
    pub autoplay: bool,
    pub resume: bool,
    pub api_key: String,
    pub api_root: String,
    pub mirrors: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            persian: true,
            volume: 75.0,
            speed: 1.0,
            player_height: 720,
            fullscreen_on_play: true,
            subtitle_color: [255; 3],
            subtitle_scale: 1.0,
            hardware: true,
            autoplay: true,
            resume: true,
            api_key: String::new(),
            api_root: String::new(),
            mirrors: true,
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub favorites: Vec<Media>,
    pub history: Vec<Resume>,
    pub downloads: Vec<DownloadRecord>,
    pub pending_downloads: Vec<crate::downloads::Pending>,
    pub preferences: Preferences,
}
impl Library {
    pub fn path() -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if dir.join("portable.flag").is_file() {
                    return dir.join("CCloud-Data/library.json");
                }
                #[cfg(target_os = "macos")]
                if let Some(parent) = dir.ancestors().nth(3) {
                    if parent.join("CCloud.portable").is_file() {
                        return parent.join("CCloud-Data/library.json");
                    }
                }
            }
        }
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("CCloud-Rust")
            .join("library.json")
    }
    pub fn load() -> Self {
        std::fs::read(Self::path())
            .ok()
            .and_then(|x| serde_json::from_slice(&x).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("tmp");
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }
    pub fn favorite(&self, m: &Media) -> bool {
        self.favorites.iter().any(|x| x.key() == m.key())
    }
    pub fn toggle(&mut self, m: &Media) -> bool {
        if self.favorite(m) {
            self.favorites.retain(|x| x.key() != m.key());
            false
        } else {
            self.favorites.insert(0, m.clone());
            true
        }
    }
    pub fn remember(&mut self, item: &PlayItem, seconds: f64, duration: f64) {
        if !seconds.is_finite() || !duration.is_finite() || seconds < 0.0 {
            return;
        }
        self.history.retain(|r| r.item.key != item.key);
        self.history.insert(
            0,
            Resume {
                item: item.clone(),
                seconds,
                duration,
                updated: unix_time(),
            },
        );
        self.history.truncate(150);
    }
    pub fn position(&self, key: &str) -> f64 {
        self.history
            .iter()
            .find(|r| r.item.key == key && (r.duration <= 0.0 || r.seconds < r.duration - 15.0))
            .map(|r| r.seconds)
            .unwrap_or(0.0)
    }
}
pub fn unix_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn iran_only_hidden_in_country_browser() {
        for s in [
            "ایران",
            " ايران ",
            "Iran",
            "IRAN",
            "Islamic Republic of Iran",
            "جمهوری اسلامی ایران",
        ] {
            assert!(!Country {
                title: s.into(),
                ..Default::default()
            }
            .visible());
        }
        for s in [
            "عراق",
            "Iranian diaspora",
            "Ireland",
            "United States",
            "آلمان",
        ] {
            assert!(Country {
                title: s.into(),
                ..Default::default()
            }
            .visible());
        }
    }
    #[test]
    fn persian_or_arabic_only_titles_are_hidden() {
        let media = |title: &str| Media {
            title: title.into(),
            ..Default::default()
        };
        for title in [
            "به روزرسانی(نصب کنار نسخه قبلی)",
            "فیلم",
            "فيلم عربي",
            "اعلام جنگ آخرین شاگرد",
        ] {
            assert!(!media(title).visible(), "{title}");
        }
        for title in [
            "Night 12",
            "Dune Part Three ( نسخه پرده ای )",
            "Soul Patrol · گشت روح",
            "Kampfansage Der letzte Schüler",
            "東京物語",
            "Начало",
        ] {
            assert!(media(title).visible(), "{title}");
        }
    }
    #[test]
    fn source_validation() {
        assert!(valid_url("https://example.org/movie.mp4"));
        assert!(valid_url("http://cdn.example.org/[01]episode.mkv"));
        assert_eq!(
            web_url("http://cdn.example.org/[01]episode.mkv"),
            "http://cdn.example.org/%5B01%5Depisode.mkv"
        );
        assert!(!valid_url("file:///etc/passwd"));
        assert!(!valid_url("https://user:pass@example.org"));
    }
    #[test]
    fn favorite_and_resume() {
        let mut l = Library::default();
        let m = Media {
            id: 1,
            kind: "movie".into(),
            ..Default::default()
        };
        l.toggle(&m);
        assert!(l.favorite(&m));
        l.toggle(&m);
        assert!(!l.favorite(&m));
        let p = PlayItem {
            key: m.key(),
            ..Default::default()
        };
        l.remember(&p, 42.0, 100.0);
        assert_eq!(l.position(&p.key), 42.0);
        l.remember(&p, 95.0, 100.0);
        assert_eq!(l.position(&p.key), 0.0);
    }
    #[test]
    fn legacy_favorites() {
        let v: Vec<Media> = serde_json::from_str(
            r#"[{"id":1,"title":"Film","type":"movie","timestamp":5,"country":[],"sources":[]}]"#,
        )
        .unwrap();
        assert_eq!(v[0].key(), "movie:1");
    }
}
