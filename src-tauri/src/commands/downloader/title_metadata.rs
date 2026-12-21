//! YouTube flat-list titles are display metadata, not reliable original titles.
//! Only full, single-video extraction is used to resolve downloadable titles.
use serde_json::{json, Value};
use std::collections::HashSet;

pub(super) const MAX_TITLE_BATCH: usize = 8;

pub(super) fn valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

pub(super) fn original_title(info: &Value) -> Option<&str> {
    info["title"].as_str().filter(|title| {
        !title.trim().is_empty() && !matches!(*title, "[Private video]" | "[Deleted video]")
    })
}

/// Accept only full extraction metadata for requested video IDs. Flat entries
/// are deliberately rejected even when they contain a non-empty title.
pub(super) fn read_title_results(stdout: &[u8], requested: &[String]) -> Vec<Value> {
    let allowed: HashSet<&str> = requested.iter().map(String::as_str).collect();
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    for line in stdout.split(|&byte| byte == b'\n') {
        let Ok(info) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if matches!(
            info["_type"].as_str(),
            Some("url" | "url_transparent" | "playlist" | "multi_video")
        ) {
            continue;
        }
        let Some(id) = info["id"].as_str().filter(|id| allowed.contains(id)) else {
            continue;
        };
        let Some(title) = original_title(&info) else {
            continue;
        };
        if !seen.insert(id.to_string()) {
            continue;
        }
        results.push(json!({
            "id": id,
            "title": title,
            "thumbnail": info["thumbnail"].as_str().unwrap_or_default()
        }));
    }
    results
}

/// Preserve Unicode/accents exactly. Substitute only characters forbidden by
/// Windows filenames and keep the component within conservative OS limits.
pub(super) fn safe_title_stem(title: &str, fallback: &str) -> String {
    let sanitized: String = title
        .chars()
        .map(|ch| match ch {
            '<' => '＜',
            '>' => '＞',
            ':' => '：',
            '"' => '＂',
            '/' => '／',
            '\\' => '＼',
            '|' => '｜',
            '?' => '？',
            '*' => '＊',
            ch if ch.is_control() => ' ',
            ch => ch,
        })
        .collect();
    let sanitized = sanitized.trim().trim_end_matches(['.', ' ']);
    let mut stem = String::new();
    let mut units = 0;
    for ch in sanitized.chars() {
        let size = if cfg!(windows) {
            ch.len_utf16()
        } else {
            ch.len_utf8()
        };
        if units + size > 230 {
            break;
        }
        stem.push(ch);
        units += size;
    }
    stem = stem.trim_end_matches(['.', ' ']).to_owned();
    if stem.is_empty() {
        return fallback.to_string();
    }
    let base = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((base.starts_with("COM") || base.starts_with("LPT"))
        && base.chars().count() == 4
        && base
            .chars()
            .last()
            .is_some_and(|c| matches!(c, '1'..='9' | '¹' | '²' | '³')))
    {
        stem.insert(0, '_');
    }
    stem
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_original_unicode_and_ignores_flat_wrong_language() {
        let data = [
            json!({"_type":"url", "id":"abcdefghijk","title":"OIL LAMP PODCAST 177"}),
            json!({"id":"abcdefghijk","title":"NGỌN ĐÈN DẦU #177 | Tin đồn nuôi vong"}),
            json!({"id":"ABCDEFGHIJK","title":"An original English title"}),
            json!({"id":"0123456789A","title":"Not requested"}),
        ]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
        let ids = vec!["abcdefghijk".to_string(), "ABCDEFGHIJK".to_string()];
        let results = read_title_results(data.as_bytes(), &ids);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["title"], "NGỌN ĐÈN DẦU #177 | Tin đồn nuôi vong");
        assert_eq!(results[1]["title"], "An original English title");
    }

    #[test]
    fn filename_keeps_diacritics_and_never_creates_paths() {
        assert_eq!(
            safe_title_stem("NGỌN ĐÈN DẦU | Tập 177: Tin đồn", "video"),
            "NGỌN ĐÈN DẦU ｜ Tập 177： Tin đồn"
        );
        assert_eq!(
            safe_title_stem("../video\\name?", "video"),
            "..／video＼name？"
        );
        assert_eq!(safe_title_stem("CON.txt", "video"), "_CON.txt");
        assert_eq!(safe_title_stem(" . ", "video"), "video");
    }

    #[test]
    fn missing_titles_are_not_replaced_with_unrelated_metadata() {
        let ids = vec!["abcdefghijk".to_string()];
        assert!(read_title_results(b"{\"id\":\"abcdefghijk\",\"title\":null}\n", &ids).is_empty());
        assert!(read_title_results(
            b"{\"id\":\"abcdefghijk\",\"title\":\"[Private video]\"}\n",
            &ids
        )
        .is_empty());
        assert!(!valid_video_id("--bad-option"));
        assert!(valid_video_id("abcdefghijk"));
    }
}
