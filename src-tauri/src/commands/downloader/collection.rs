//! Flat collection discovery. Only individual video URLs enter the download queue.
use reqwest::Url;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};

fn youtube_host(url: &Url) -> bool {
    matches!(
        url.host_str(),
        Some(
            "youtube.com"
                | "www.youtube.com"
                | "m.youtube.com"
                | "music.youtube.com"
                | "youtu.be"
                | "www.youtu.be"
        )
    )
}

fn parse_http(value: &str) -> Option<Url> {
    Url::parse(value)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
}

pub(super) fn is_youtube(value: &str) -> bool {
    parse_http(value).is_some_and(|url| youtube_host(&url))
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

/// A channel tab pasted by the user means the whole channel, not just that tab.
/// Nested tab references returned by the extractor must retain their tab instead.
pub(super) fn collection_url(value: &str, whole_channel: bool) -> Option<String> {
    let url = parse_http(value)?;
    if !youtube_host(&url) {
        return None;
    }
    if let Some((_, id)) = url
        .query_pairs()
        .find(|(key, value)| key == "list" && valid_id(value))
    {
        return Some(format!("https://www.youtube.com/playlist?list={id}"));
    }
    if matches!(url.host_str(), Some("youtu.be" | "www.youtu.be")) {
        return None;
    }
    let mut parts = url.path_segments()?.filter(|part| !part.is_empty());
    let first = parts.next()?;
    let channel_path = if first.starts_with('@') && first.len() > 1 {
        format!("/{first}")
    } else if matches!(first, "channel" | "c" | "user") {
        format!("/{first}/{}", parts.next()?)
    } else {
        return None;
    };
    let path = if whole_channel {
        channel_path
    } else {
        url.path().trim_end_matches('/').to_string()
    };
    Some(format!("https://www.youtube.com{path}"))
}

pub(super) fn video_id(value: &str) -> Option<String> {
    let id = if let Some(url) = parse_http(value) {
        if !youtube_host(&url) {
            return None;
        }
        let mut parts = url.path_segments()?.filter(|part| !part.is_empty());
        let first = parts.next()?;
        match (url.host_str(), first) {
            (Some("youtu.be" | "www.youtu.be"), id) => id.to_string(),
            (_, "watch") => url
                .query_pairs()
                .find(|(key, _)| key == "v")?
                .1
                .into_owned(),
            (_, "shorts" | "live" | "embed" | "v") => parts.next()?.to_string(),
            _ => return None,
        }
    } else {
        value.to_string()
    };
    (id.len() == 11 && valid_id(&id)).then_some(id)
}

// Use YouTube's own tab/URL information rather than duration or aspect ratio.
// A short video in the Videos tab is not necessarily a YouTube Short.
fn tab_kind(link: &str) -> Option<&'static str> {
    let url = parse_http(link)?;
    if !youtube_host(&url) || video_id(link).is_some() {
        return None;
    }
    let root = collection_url(link, true)?;
    let original = collection_url(link, false)?;
    match original.strip_prefix(&root)? {
        "/shorts" => Some("shorts"),
        "/videos" | "/streams" => Some("regular"),
        _ => None,
    }
}

fn link_kind(link: &str) -> Option<&'static str> {
    let url = parse_http(link)?;
    if !youtube_host(&url) || video_id(link).is_none() {
        return None;
    }
    match url.path_segments()?.next()? {
        "shorts" => Some("shorts"),
        "watch" | "live" => Some("regular"),
        _ => None,
    }
}

fn video_kind(value: &Value, hint: Option<&'static str>, source: &str) -> &'static str {
    let links = [
        value["url"].as_str(),
        value["webpage_url"].as_str(),
        Some(source),
    ];
    if value["is_short"].as_bool() == Some(true)
        || hint == Some("shorts")
        || links
            .iter()
            .flatten()
            .any(|link| link_kind(link) == Some("shorts"))
    {
        return "shorts";
    }
    if value["is_short"].as_bool() == Some(false)
        || value["live_status"].as_str() == Some("was_live")
        || hint == Some("regular")
        || links
            .iter()
            .flatten()
            .any(|link| link_kind(link) == Some("regular"))
    {
        return "regular";
    }
    "unknown"
}

pub(super) fn single_video_kind(value: &Value, source: &str) -> &'static str {
    video_kind(value, None, source)
}

#[derive(Default)]
pub(super) struct CollectionEntries {
    pub entries: Vec<Value>,
    pub duplicates: usize,
    pub skipped: usize,
    pub incomplete: bool,
    pub pending: VecDeque<String>,
    seen: HashMap<String, usize>,
}

impl CollectionEntries {
    #[cfg(test)]
    pub(super) fn collect(&mut self, value: &Value, youtube: bool) {
        self.collect_from(value, youtube, "");
    }

    pub(super) fn collect_from(&mut self, value: &Value, youtube: bool, source: &str) {
        self.collect_with_hint(value, youtube, tab_kind(source));
    }

    fn collect_with_hint(&mut self, value: &Value, youtube: bool, inherited: Option<&'static str>) {
        if value["_creator_hub_incomplete"].as_bool() == Some(true) {
            self.incomplete = true;
        }
        if let Some(children) = value["entries"].as_array() {
            let hint = [
                value["webpage_url"].as_str(),
                value["original_url"].as_str(),
                value["url"].as_str(),
            ]
            .iter()
            .flatten()
            .find_map(|link| tab_kind(link))
            .or(inherited);
            // A published total can exceed the results returned on an incomplete scan.
            if value["playlist_count"]
                .as_u64()
                .is_some_and(|count| count > children.len() as u64)
            {
                self.incomplete = true;
            }
            for child in children {
                self.collect_with_hint(child, youtube, hint);
            }
            return;
        }

        if value.is_null() {
            self.skipped += 1;
            return;
        }
        let title = value["title"].as_str().unwrap_or_default();
        if matches!(
            value["availability"].as_str(),
            Some("private" | "premium_only" | "subscriber_only" | "needs_auth")
        ) || matches!(
            value["live_status"].as_str(),
            Some("is_live" | "is_upcoming")
        ) || matches!(title, "[Private video]" | "[Deleted video]")
        {
            self.skipped += 1;
            return;
        }

        let links = [value["webpage_url"].as_str(), value["url"].as_str()];
        if let Some(nested) = links.iter().flatten().find_map(|link| {
            // A watch URL may carry playlist context; it is still a video leaf.
            if video_id(link).is_some() {
                None
            } else {
                collection_url(link, false)
            }
        }) {
            self.pending.push_back(nested);
            return;
        }

        if value["_type"].as_str() == Some("playlist")
            || value["ie_key"].as_str() == Some("YoutubeTab")
        {
            self.skipped += 1;
            self.incomplete = true;
            return;
        }
        let youtube_entry = youtube || value["ie_key"].as_str() == Some("Youtube");
        let id = links
            .iter()
            .flatten()
            .filter(|link| youtube_entry || is_youtube(link))
            .find_map(|link| video_id(link))
            .or_else(|| {
                youtube_entry
                    .then(|| value["id"].as_str().and_then(video_id))
                    .flatten()
            });
        let (url, thumbnail_fallback) = if let Some(id) = id {
            (
                format!("https://www.youtube.com/watch?v={id}"),
                format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
            )
        } else if !youtube {
            match links
                .iter()
                .flatten()
                .find(|link| parse_http(link).is_some())
            {
                Some(link) => (link.to_string(), String::new()),
                None => {
                    self.skipped += 1;
                    return;
                }
            }
        } else {
            self.skipped += 1;
            return;
        };

        let kind = video_kind(value, inherited, "");
        if let Some(&index) = self.seen.get(&url) {
            self.duplicates += 1;
            // A Short can also appear as a watch URL in another list. Preserve
            // explicit Shorts evidence instead of keeping the first label.
            let old = self.entries[index]["videoKind"]
                .as_str()
                .unwrap_or("unknown");
            if (old == "unknown" && kind != "unknown") || (old != "shorts" && kind == "shorts") {
                self.entries[index]["videoKind"] = json!(kind);
            }
            return;
        }
        self.seen.insert(url.clone(), self.entries.len());
        let thumbnail = value["thumbnail"]
            .as_str()
            .or_else(|| {
                value["thumbnails"]
                    .as_array()?
                    .iter()
                    .rev()
                    .find_map(|item| item["url"].as_str())
            })
            .unwrap_or(&thumbnail_fallback);
        self.entries.push(json!({
            // In flat YouTube listings, title may be machine translated or
            // stale. Do not expose it as the downloadable original title.
            "title": if youtube_entry || is_youtube(&url) || title.is_empty() { &url } else { title },
            "titleResolved": !(youtube_entry || is_youtube(&url)),
            "url": url,
            "thumbnail": thumbnail,
            "videoKind": kind,
            "availableResolutions": ["best"]
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_channel_and_playlist_links() {
        for (input, expected) in [
            (
                "https://www.youtube.com/@creator/videos?view=0",
                "https://www.youtube.com/@creator",
            ),
            (
                "https://m.youtube.com/channel/UC123/shorts",
                "https://www.youtube.com/channel/UC123",
            ),
            (
                "https://youtube.com/c/Example/featured",
                "https://www.youtube.com/c/Example",
            ),
            (
                "https://youtube.com/user/Example/streams",
                "https://www.youtube.com/user/Example",
            ),
            (
                "https://youtu.be/abcdefghijk?list=PL_123",
                "https://www.youtube.com/playlist?list=PL_123",
            ),
            (
                "https://youtube.com/playlist?list=PL_123&si=token",
                "https://www.youtube.com/playlist?list=PL_123",
            ),
        ] {
            assert_eq!(collection_url(input, true).as_deref(), Some(expected));
        }
        assert_eq!(
            collection_url("https://youtube.com/@creator/shorts", false).as_deref(),
            Some("https://www.youtube.com/@creator/shorts")
        );
        assert_eq!(
            collection_url("https://youtube.com/watch?v=abcdefghijk", true),
            None
        );
        assert_eq!(
            collection_url("https://youtube.com.evil.test/@creator", true),
            None
        );
    }

    #[test]
    fn flattens_nested_channel_tabs_and_filters_duplicates_and_unavailable() {
        let metadata = json!({"entries": [
            {"title": "Videos", "entries": [
                {"id":"abcdefghijk", "title":"Long video", "url":"abcdefghijk"},
                {"id":"lmnopqrstuv", "title":"Private", "availability":"private"},
                null
            ]},
            {"title": "Shorts", "entries": [
                {"url":"https://youtube.com/shorts/12345678901", "title":"Short", "thumbnails":[{"url":"https://example.com/thumb.jpg"}]},
                {"url":"https://youtu.be/abcdefghijk", "title":"Repeated"}
            ]},
            {"url":"https://youtube.com/@creator/streams", "ie_key":"YoutubeTab"},
            {"id":"ABCDEFGHIJK","live_status":"is_upcoming"},
            {"id":"0123456789A","title":"Past stream","live_status":"was_live"}
        ]});
        let mut result = CollectionEntries::default();
        result.collect(&metadata, true);
        assert_eq!(result.entries.len(), 3);
        assert_eq!(result.duplicates, 1);
        assert_eq!(result.skipped, 3);
        assert_eq!(
            result.pending.pop_front().as_deref(),
            Some("https://www.youtube.com/@creator/streams")
        );
        assert_eq!(
            result.entries[0]["url"],
            "https://www.youtube.com/watch?v=abcdefghijk"
        );
        assert_eq!(
            result.entries[1]["thumbnail"],
            "https://example.com/thumb.jpg"
        );
        assert_eq!(
            result.entries[2]["url"],
            "https://www.youtube.com/watch?v=0123456789A"
        );
    }

    #[test]
    fn flags_partial_results_and_never_uses_parent_collection_as_video() {
        let mut result = CollectionEntries::default();
        result.collect(&json!({"playlist_count": 4, "entries": [
            {"title":"Missing URL"}, {"url":"https://youtube.com/watch?v=abcdefghijk&list=PL_123"}
        ]}), true);
        assert!(result.incomplete);
        assert_eq!(result.skipped, 1);
        assert_eq!(result.entries.len(), 1);
        assert!(result.pending.is_empty());
        assert_eq!(
            result.entries[0]["url"],
            "https://www.youtube.com/watch?v=abcdefghijk"
        );
    }

    #[test]
    fn retains_other_platform_playlist_video_urls() {
        let mut result = CollectionEntries::default();
        result.collect(
            &json!({"entries": [{"url":"https://example.org/video/123","title":"Example"}]}),
            false,
        );
        assert_eq!(result.entries[0]["url"], "https://example.org/video/123");
    }

    #[test]
    fn retains_partial_extractor_results_and_reports_incomplete_scan() {
        let mut result = CollectionEntries::default();
        result.collect(
            &json!({"_creator_hub_incomplete": true, "entries": [{"id": "abcdefghijk"}]}),
            true,
        );
        assert_eq!(result.entries.len(), 1);
        assert!(result.incomplete);
    }

    #[test]
    fn classifies_mixed_playlists_using_urls_not_duration() {
        let mut result = CollectionEntries::default();
        result.collect(
            &json!({"entries": [
                {"url":"https://youtube.com/watch?v=abcdefghijk","duration":15},
                {"url":"https://youtube.com/shorts/ABCDEFGHIJK","duration":170},
                {"url":"https://youtube.com/live/12345678901","live_status":"was_live"},
                {"id":"0123456789A"}
            ]}),
            true,
        );
        let kinds: Vec<&str> = result
            .entries
            .iter()
            .map(|entry| entry["videoKind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["regular", "shorts", "regular", "unknown"]);
    }

    #[test]
    fn keeps_tab_evidence_when_extractor_returns_bare_ids() {
        let mut result = CollectionEntries::default();
        result.collect(&json!({"entries": [
            {"webpage_url":"https://youtube.com/@creator/videos", "entries":[{"id":"abcdefghijk"}]},
            {"webpage_url":"https://youtube.com/@creator/shorts", "entries":[{"id":"ABCDEFGHIJK"}]}
        ]}), true);
        result.collect_from(
            &json!({"entries":[{"id":"12345678901"}]}),
            true,
            "https://www.youtube.com/@creator/streams",
        );
        let kinds: Vec<&str> = result
            .entries
            .iter()
            .map(|entry| entry["videoKind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["regular", "shorts", "regular"]);
    }

    #[test]
    fn duplicate_watch_url_never_overrides_explicit_shorts_evidence() {
        let mut result = CollectionEntries::default();
        result.collect(
            &json!({"entries": [
                {"url":"https://youtube.com/watch?v=abcdefghijk"},
                {"url":"https://youtube.com/shorts/abcdefghijk"},
                {"url":"https://youtu.be/abcdefghijk"}
            ]}),
            true,
        );
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.duplicates, 2);
        assert_eq!(result.entries[0]["videoKind"], "shorts");
    }

    #[test]
    fn youtube_flat_titles_are_provisional_and_never_returned_as_original() {
        let mut result = CollectionEntries::default();
        result.collect(&json!({"entries":[
            {"url":"https://youtube.com/watch?v=abcdefghijk","title":"Auto translated English title"}
        ]}), true);
        assert_eq!(
            result.entries[0]["title"],
            "https://www.youtube.com/watch?v=abcdefghijk"
        );
        assert_eq!(result.entries[0]["titleResolved"], false);
    }
}
