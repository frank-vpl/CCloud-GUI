use crate::model::*;
use reqwest::blocking::Client;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{sync::mpsc, thread, time::Duration};
const ROOT: &str = "https://server-hi-speed-iran.info/api";
const PUBLIC_KEY: &str = "4F5A9C3D9A86FA54EACEDDD635185"; // Same public client identifier as the upstream MIT app.
const MIRRORS: [&str; 2] = [
    "https://hostinnegar.com/api",
    "https://windowsdiba.info/api",
];
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    Movies { genre: i64, page: u32, sort: Sort },
    Series { genre: i64, page: u32, sort: Sort },
    Country { id: i64, page: u32, sort: Sort },
    Search(String),
    Countries,
    Genres,
    Seasons(i64),
    Update,
}
#[derive(Debug, Clone)]
pub struct Release {
    pub tag: String,
    pub url: String,
    pub appimage: Option<String>,
    pub sums: Option<String>,
}
#[derive(Debug, Clone)]
pub enum Data {
    Media(Vec<Media>),
    Countries(Vec<Country>),
    Genres(Vec<Genre>),
    Seasons(Vec<Season>),
    Update(Option<Release>),
}
pub struct Response {
    pub id: u64,
    pub query: Query,
    pub result: Result<Data, String>,
}
#[derive(Clone)]
pub struct Api {
    pub(crate) client: Client,
    root: String,
    key: String,
    mirrors: bool,
}
fn http() -> Client {
    Client::builder()
        .user_agent("CCloud-Rust/2.2.5")
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(22))
        .build()
        .expect("TLS HTTP client")
}
fn tolerant<T: DeserializeOwned>(v: Value) -> Result<Vec<T>, String> {
    let arr = v
        .as_array()
        .ok_or("Expected an array from catalog server")?;
    let parsed: Vec<T> = arr
        .iter()
        .filter_map(|x| serde_json::from_value(x.clone()).ok())
        .collect();
    if !arr.is_empty() && parsed.is_empty() {
        return Err("The catalog response format has changed".into());
    }
    Ok(parsed)
}
impl Api {
    pub fn new(p: &Preferences) -> Self {
        let custom = p.api_root.trim();
        Self {
            client: http(),
            root: if custom.is_empty() {
                ROOT.into()
            } else {
                custom.trim_end_matches('/').into()
            },
            key: if p.api_key.trim().is_empty() {
                PUBLIC_KEY.into()
            } else {
                p.api_key.trim().into()
            },
            mirrors: p.mirrors && custom.is_empty(),
        }
    }
    fn endpoint(&self, q: &Query) -> String {
        let k = &self.key;
        match q {
            Query::Movies { genre, page, sort } => {
                format!("movie/by/filtres/{genre}/{}/{page}/{k}/", sort.api())
            }
            Query::Series { genre, page, sort } => {
                format!("serie/by/filtres/{genre}/{}/{page}/{k}/", sort.api())
            }
            Query::Country { id, page, sort } => {
                format!("poster/by/filtres/0/{id}/{}/{page}/{k}/", sort.api())
            }
            Query::Search(s) => format!(
                "search/{}/{k}/",
                url::form_urlencoded::byte_serialize(s.as_bytes())
                    .collect::<String>()
                    .replace('+', "%20")
            ),
            Query::Countries => format!("country/all/{k}/"),
            Query::Genres => format!("genre/all/{k}/"),
            Query::Seasons(id) => format!("season/by/serie/{id}/{k}/"),
            Query::Update => String::new(),
        }
    }
    fn get(&self, q: &Query) -> Result<Data, String> {
        if matches!(q, Query::Update) {
            let v: Value = self
                .client
                .get("https://api.github.com/repos/frank-vpl/CCloud-GUI/releases/latest")
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.json())
                .map_err(|_| "Could not check original project releases".to_owned())?;
            let asset = |name: &str| {
                v["assets"].as_array().and_then(|assets| {
                    assets
                        .iter()
                        .find(|a| a["name"].as_str() == Some(name))
                        .and_then(|a| a["browser_download_url"].as_str())
                        .map(str::to_owned)
                })
            };
            return Ok(Data::Update(
                v["tag_name"]
                    .as_str()
                    .zip(v["html_url"].as_str())
                    .map(|(tag, url)| Release {
                        tag: tag.into(),
                        url: url.into(),
                        appimage: asset("CCloud-linux-x86_64.AppImage"),
                        sums: asset("SHA256SUMS.txt"),
                    }),
            ));
        }
        let path = self.endpoint(q);
        let roots =
            std::iter::once(self.root.as_str()).chain(MIRRORS.into_iter().filter(|_| self.mirrors));
        for root in roots {
            if !valid_url(root) {
                continue;
            }
            let result = self
                .client
                .get(format!("{root}/{path}"))
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.json::<Value>());
            if let Ok(v) = result {
                let parsed = match q {
                    Query::Countries => tolerant::<Country>(v).map(|mut cs| {
                        cs.retain(|c| c.visible() && c.id > 0);
                        cs.sort_by(|a, b| a.title.cmp(&b.title));
                        Data::Countries(cs)
                    }),
                    Query::Genres => tolerant::<Genre>(v).map(|mut gs| {
                        gs.retain(|g| g.id > 0);
                        gs.sort_by(|a, b| a.title.cmp(&b.title));
                        Data::Genres(gs)
                    }),
                    Query::Seasons(_) => tolerant::<Season>(v).map(Data::Seasons),
                    Query::Search(_) => {
                        tolerant::<Media>(v.get("posters").cloned().unwrap_or(Value::Null))
                            .map(Data::Media)
                    }
                    _ => tolerant::<Media>(v).map(Data::Media),
                };
                if let Ok(data) = parsed {
                    return Ok(data);
                }
            }
        }
        Err("Catalog servers are unavailable or returned an invalid response. Check connection and retry.".into())
    }
    pub fn request(
        &self,
        id: u64,
        query: Query,
        tx: mpsc::Sender<Response>,
        ctx: eframe::egui::Context,
    ) {
        let api = self.clone();
        thread::spawn(move || {
            let result = api.get(&query);
            let _ = tx.send(Response { id, query, result });
            ctx.request_repaint();
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_routes() {
        let a = Api::new(&Preferences::default());
        assert!(a
            .endpoint(&Query::Movies {
                genre: 4,
                page: 2,
                sort: Sort::Imdb
            })
            .starts_with("movie/by/filtres/4/imdb/2/"));
        assert!(a
            .endpoint(&Query::Country {
                id: 5,
                page: 0,
                sort: Sort::Latest
            })
            .starts_with("poster/by/filtres/0/5/created/0/"));
        assert!(a
            .endpoint(&Query::Search("a/b c".into()))
            .starts_with("search/a%2Fb%20c/"));
    }
    #[test]
    fn season_with_nullable_episode_metadata() {
        let v = serde_json::json!([{"id":7,"title":"فصل اول","episodes":[
            {"id":22,"title":"قسمت ۱","description":null,"duration":null,"sources":[
                {"id":23,"quality":"720","type":"mkv","url":"https://example.org/1.mkv"}
            ]}
        ]}]);
        let seasons = tolerant::<Season>(v).unwrap();
        let first = &seasons[0].episodes[0];
        assert_eq!(first.id, 22);
        assert!(first.description.is_empty());
        assert!(first.sources[0].valid());
    }
    #[test]
    fn bad_item_not_fatal() {
        let m = tolerant::<Media>(serde_json::json!([{"id":3,"title":"test"},null])).unwrap();
        assert_eq!(m.len(), 1);
    }
}
#[cfg(test)]
#[test]
fn live_upstream_catalog() {
    if std::env::var_os("CCLOUD_LIVE_TEST").is_none() {
        return;
    }
    let a = Api::new(&Preferences::default());
    let q = Query::Movies {
        genre: 0,
        page: 0,
        sort: Sort::Latest,
    };
    assert!(matches!(a.get(&q).unwrap(),Data::Media(v) if !v.is_empty()));
    assert!(
        matches!(a.get(&Query::Countries).unwrap(),Data::Countries(v) if !v.is_empty() && v.iter().all(Country::visible))
    );
}

#[cfg(test)]
#[test]
fn live_series_and_episodes() {
    if std::env::var_os("CCLOUD_LIVE_TEST").is_none() {
        return;
    }
    let api = Api::new(&Preferences::default());
    let Data::Media(media) = api
        .get(&Query::Series {
            genre: 0,
            page: 0,
            sort: Sort::Latest,
        })
        .unwrap()
    else {
        panic!("expected series list")
    };
    let mut valid = 0;
    for m in media.iter().filter(|m| m.series()).take(3) {
        if let Ok(Data::Seasons(s)) = api.get(&Query::Seasons(m.id)) {
            let count = s
                .iter()
                .flat_map(|season| &season.episodes)
                .filter(|episode| episode.sources.iter().any(Source::valid))
                .count();
            eprintln!(
                "series {}: {} seasons, {count} episodes with sources",
                m.id,
                s.len()
            );
            valid += count;
        }
    }
    assert!(
        valid > 0,
        "expected at least one series with episode sources"
    );
}
