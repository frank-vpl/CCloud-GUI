// Parse the Persian metadata that the upstream API embeds in descriptions.
// Keep the untouched description available in the details disclosure.
use crate::model::Media;

pub fn field<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once([':', '：'])?;
        let v = value.trim();
        (!v.is_empty() && prefixes.iter().any(|k| key.trim().starts_with(k))).then_some(v)
    })
}
impl Media {
    pub fn display_title(&self, fa: bool) -> &str {
        if fa {
            field(
                &self.description,
                &["نام پارسی", "نام فارسی", "عنوان فارسی", "عنوان پارسی"],
            )
            .unwrap_or(&self.title)
        } else {
            &self.title
        }
    }
    /// Clipboard content stays in logical Unicode order. The bidi shaping
    /// used by the renderer must never leak into pasted Persian text.
    pub fn clipboard_text(&self, fa: bool) -> String {
        let title = self.display_title(fa).trim();
        let mut lines = vec![title.to_owned()];
        if !self.title.trim().is_empty() && title != self.title.trim() {
            lines.push(self.title.trim().to_owned());
        }
        let mut facts = self.facts(fa);
        if self.imdb > 0. {
            facts.push(format!("IMDb {:.1}/10", self.imdb));
        }
        let country = self
            .countries
            .iter()
            .map(|c| c.title.trim())
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>()
            .join(if fa { "، " } else { ", " });
        if !country.is_empty() {
            facts.push(country);
        }
        lines.push(facts.join("   •   "));
        if !self.description.trim().is_empty() {
            lines.push(String::new());
            lines.push(self.description.trim().to_owned());
        }
        lines.join("\n")
    }

    pub fn story(&self) -> String {
        let mut story = String::new();
        let mut found = false;
        let mut fallback = None;
        for raw in self.description.lines() {
            let s = raw.trim();
            if s.is_empty() {
                continue;
            }
            if s.starts_with("خلاصه")
                || s.starts_with("داستان فیلم")
                || s.starts_with("داستان سریال")
                || s.starts_with("Synopsis")
                || s.starts_with("درباره فیلم")
            {
                found = true;
                if let Some((_, desc)) = s.split_once([':', '：']) {
                    story.push_str(desc.trim());
                } else if s.chars().count() > 24 {
                    story.push_str(s);
                }
                continue;
            }
            if s.starts_with("زیرنویس")
                || s.starts_with("دوبله")
                || s.starts_with("برای تماش")
                || s.starts_with("وضعیت")
                || s.starts_with("دانلود")
            {
                if found {
                    break;
                } else {
                    continue;
                }
            }
            if found {
                if s.split_once(':')
                    .is_some_and(|(k, _)| k.chars().count() < 19)
                {
                    break;
                }
                if !story.is_empty() {
                    story.push(' ');
                }
                story.push_str(s);
            } else if fallback.is_none() && !s.contains(':') {
                fallback = Some(s);
            }
        }
        if story.is_empty() {
            fallback.unwrap_or_default().to_owned()
        } else {
            story
        }
    }
    pub fn facts(&self, fa: bool) -> Vec<String> {
        let mut facts = Vec::new();
        if self.year > 0 {
            facts.push(self.year.to_string());
        }
        if let Some(d) = self
            .duration
            .as_deref()
            .filter(|d| !d.is_empty() && *d != "N/A")
        {
            facts.push(if fa {
                d.replace("min", "دقیقه")
            } else {
                d.into()
            });
        }
        facts.extend(self.genres.iter().take(3).map(|g| g.title.clone()));
        if facts.is_empty() {
            facts.push(
                match (self.series(), fa) {
                    (true, true) => "سریال",
                    (false, true) => "فیلم",
                    (true, false) => "Series",
                    _ => "Movie",
                }
                .into(),
            );
        }
        facts
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_rtl_catalog_copy() {
        let mut m=Media{title:"Film".into(),description:"نام پارسی سریال :   شب روشن\r\nخلاصه داستان :\n\nداستان قسمت 12\nدر شهر لندن.\nزیرنویس چسبیده".into(),..Default::default()};
        assert_eq!(m.display_title(true), "شب روشن");
        assert_eq!(m.display_title(false), "Film");
        assert_eq!(m.story(), "داستان قسمت 12 در شهر لندن.");
        m.description = "خلاصه: صبح می‌شود.".into();
        assert_eq!(m.story(), "صبح می‌شود.");
    }
}
