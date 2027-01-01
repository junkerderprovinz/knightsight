//! A round as one HTML file with the pictures inside, for when there is no assistant to fetch
//! the notes.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde_json::{Map, Value};

use crate::lang::Lang;

const STYLE: &str = "body { font: 15px/1.5 \"Noto Sans\", system-ui, sans-serif; max-width: 960px; margin: 32px auto; padding: 0 16px; background: #f4f4f4; color: #161616; }
article { background: #fff; border-radius: 10px; padding: 16px 20px; margin: 16px 0; }
img { max-width: 100%; border-radius: 6px; }
figure { margin: 12px 0; } figcaption { color: #6f6f6f; font-size: 13px; font-weight: 600; }
.meta { color: #6f6f6f; font-size: 13px; }
.approved { display: inline-block; padding: 6px 14px; border-radius: 6px; background: #42be65; color: #161616; font-weight: 600; }
@media (prefers-color-scheme: dark) { body { background: #161616; color: #f4f4f4; } article { background: #262626; } .meta { color: #8d8d8d; } }
";

pub fn page(fields: &Map<String, Value>, places: &BTreeMap<String, String>, lang: Lang) -> String {
    let text = |key: &str| fields.get(key).and_then(Value::as_str).unwrap_or_default();
    let heading = lang.fill("page.heading", &[("title", text("title"))]);
    let round = fields.get("round").and_then(Value::as_u64).unwrap_or_default();
    let sent = text("sent").replacen('T', " ", 1).trim_end_matches('Z').get(..16).map(|time| format!("{time} UTC")).unwrap_or_default();
    let round = lang.fill("page.round", &[("round", &round.to_string()), ("sent", &sent)]);
    let direction = if lang.right_to_left() { " dir=\"rtl\"" } else { "" };

    let mut page = String::new();
    let _ = write!(page, "<!doctype html>\n<html lang=\"{}\"{direction}>\n<meta charset=\"utf-8\">\n<title>{}</title>\n<style>\n{STYLE}</style>\n", lang.code(), escape(&heading));
    let _ = writeln!(page, "<h1>{}</h1>\n<p class=\"meta\">{}</p>", escape(&heading), escape(&round));
    if fields.contains_key("approved") {
        let _ = writeln!(page, "<p class=\"approved\">{}</p>", escape(lang.word("page.approved")));
    }
    match fields.get("pictures").and_then(Value::as_array) {
        None => {
            let _ = writeln!(page, "{}", image(text("image")));
        }
        Some(pictures) => {
            for (i, picture) in pictures.iter().enumerate() {
                let notes: Vec<String> = picture["notes"].as_array().into_iter().flatten().map(Value::to_string).collect();
                let key = if notes.len() == 1 { "page.pictureNote" } else { "page.pictureNotes" };
                let caption = lang.fill(key, &[("picture", &(i + 1).to_string()), ("notes", &notes.join(", "))]);
                let _ = writeln!(page, "<figure>{}<figcaption>{}</figcaption></figure>", image(picture["image"].as_str().unwrap_or_default()), escape(&caption));
            }
        }
    }
    for note in fields.get("notes").and_then(Value::as_array).into_iter().flatten() {
        let number = note["number"].as_u64().unwrap_or_default();
        let _ = writeln!(page, "<article>\n<h2>{}</h2>\n<p>{}</p>", escape(&lang.fill("note.title", &[("number", &number.to_string())])), escape(note["text"].as_str().unwrap_or_default()).replace('\n', "<br>"));
        let author = note["author"].as_str().unwrap_or_default();
        if !author.is_empty() {
            let _ = writeln!(page, "<p class=\"meta\">{}</p>", escape(&lang.fill("page.author", &[("name", author)])));
        }
        let marks = note["marks"].as_array().map(Vec::as_slice).unwrap_or_default();
        for mark in marks {
            let label = mark["label"].as_str().unwrap_or_default();
            let place = match mark.get("strokes").and_then(Value::as_array) {
                Some(strokes) => Some(drawn(strokes, lang)),
                None => places.get(label).cloned(),
            };
            let picture = image(mark["image"].as_str().unwrap_or_default());
            if marks.len() > 1 {
                let caption = match &place {
                    Some(place) => format!("{label}, {place}"),
                    None => label.to_owned(),
                };
                let _ = writeln!(page, "<figure>{picture}<figcaption>{}</figcaption></figure>", escape(&caption));
            } else {
                let _ = writeln!(page, "{picture}");
                if let Some(place) = place {
                    let _ = writeln!(page, "<p class=\"meta\">{}</p>", escape(&place));
                }
            }
        }
        page.push_str("</article>\n");
    }
    page
}

/// The widths of a drawing's strokes, in the picture's pixels.
fn drawn(strokes: &[Value], lang: Lang) -> String {
    let widths: Vec<String> = strokes
        .iter()
        .map(|stroke| {
            let width = (stroke["width"].as_f64().unwrap_or_default() * 10.0).round() / 10.0;
            format!("{} px", width.to_string().replace('.', lang.word("page.decimal")))
        })
        .collect();
    lang.fill("page.drawing", &[("widths", &widths.join(", "))])
}

fn image(png: &str) -> String {
    format!("<img src=\"data:image/png;base64,{png}\" alt=\"\">")
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn round(extra: Value) -> Map<String, Value> {
        let mut fields = json!({
            "round": 2, "sent": "2026-12-26T09:41:07Z", "title": "Shop <beta>", "image": "AAA",
            "notes": [
                {"number": 1, "text": "Too wide\nreally", "author": "Sam", "marks": [{"label": "1", "image": "BBB"}]},
                {"number": 2, "text": "Here", "author": "", "marks": [
                    {"label": "2a", "image": "CCC"},
                    {"label": "2b", "image": "DDD", "drawing": true, "strokes": [{"width": 7.5, "points": []}, {"width": 3.0, "points": []}]}
                ]}
            ]
        });
        for (key, value) in extra.as_object().unwrap() {
            fields[key] = value.clone();
        }
        fields.as_object().unwrap().clone()
    }

    #[test]
    fn the_page_shows_title_round_time_picture_and_every_note() {
        let page = page(&round(json!({})), &BTreeMap::new(), Lang::En);
        assert!(page.starts_with("<!doctype html>\n<html lang=\"en\">"));
        assert!(page.contains("<h1>Pinboard notes on Shop &lt;beta&gt;</h1>"));
        assert!(page.contains("Round 2, 2026-12-26 09:41 UTC"));
        assert!(page.contains("<img src=\"data:image/png;base64,AAA\" alt=\"\">"));
        assert!(page.contains("<h2>Note 1</h2>\n<p>Too wide<br>really</p>\n<p class=\"meta\">from Sam</p>"));
        assert!(!page.contains("<p class=\"approved\">"));
    }

    #[test]
    fn a_single_mark_shows_its_place_below_and_several_get_captions() {
        let places = BTreeMap::from([("1".to_owned(), "button \"Pay\"".to_owned()), ("2a".to_owned(), "link \"Help\"".to_owned())]);
        let page = page(&round(json!({})), &places, Lang::En);
        assert!(page.contains("BBB\" alt=\"\">\n<p class=\"meta\">button &quot;Pay&quot;</p>"));
        assert!(page.contains("<figcaption>2a, link &quot;Help&quot;</figcaption>"));
        assert!(page.contains("<figcaption>2b, Drawing: 7.5 px, 3 px</figcaption>"));
    }

    #[test]
    fn an_approval_and_several_pictures_show_in_german() {
        let pictures = json!({"approved": true, "pictures": [{"image": "P1", "notes": [1]}, {"image": "P2", "notes": [2, 3]}]});
        let page = page(&round(pictures), &BTreeMap::new(), Lang::De);
        assert!(page.contains("<p class=\"approved\">Abgenommen: alles passt</p>"));
        assert!(page.contains("<figcaption>Bild 1: Notiz 1</figcaption>"));
        assert!(page.contains("<figcaption>Bild 2: Notizen 2, 3</figcaption>"));
        assert!(page.contains("Zeichnung: 7,5 px, 3 px"));
        assert!(!page.contains("base64,AAA"));
    }

    #[test]
    fn a_language_written_from_the_right_turns_the_page_around() {
        let page = page(&round(json!({})), &BTreeMap::new(), Lang::Ar);
        assert!(page.contains("<html lang=\"ar\" dir=\"rtl\">"));
    }
}
