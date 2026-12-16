use crate::{
    model::{Article, Enclosure},
    utils::article_id,
};

/// Unix timestamp (seconds) of the entry: `updated`, falling back to
/// `published`. `None` when the feed provides neither.
pub(super) fn entry_timestamp(entry: &feed_rs::model::Entry) -> Option<i64> {
    entry
        .updated
        .as_ref()
        .or(entry.published.as_ref())
        .map(|date| date.timestamp().as_second())
}

/// Convert a `feed_rs` entry into our internal [`Article`].
///
/// * `feed_id`  — XXH3 hash of the parent feed.
/// * `now_ts`   — Unix timestamp (seconds) recorded as `added_at`, and used
///   as the date of entries that have none (same default as the retention
///   check in the filter, so the two steps agree on the article's age).
pub(super) fn entry_to_article(
    entry: &feed_rs::model::Entry,
    feed_id: u64,
    now_ts: i64,
) -> Article {
    let id = article_id(feed_id, &entry.id);

    let title = entry
        .title
        .as_ref()
        .map(|t| t.content.clone())
        .unwrap_or_default();

    let url = entry
        .links
        .first()
        .map(|l| l.href.clone())
        .unwrap_or_else(|| entry.id.clone());

    let content = entry
        .content
        .as_ref()
        .and_then(|c| c.body.clone())
        .unwrap_or_default();

    let summary = entry.summary.as_ref().map(|s| s.content.clone());

    let timestamp = entry_timestamp(entry).unwrap_or(now_ts);

    let enclosures: Vec<Enclosure> = entry
        .media
        .iter()
        .flat_map(|m| m.content.iter())
        .filter_map(|mc| {
            let url = mc.url.as_ref()?.to_string();
            Some(Enclosure {
                url,
                mime_type: mc
                    .content_type
                    .as_ref()
                    .map(|ct| ct.to_string())
                    .unwrap_or_default(),
                length: mc.size,
            })
        })
        .collect();

    Article {
        id,
        feed_id,
        title,
        url,
        content,
        summary,
        timestamp,
        added_at: now_ts,
        enclosures,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_rss(id: &str, title: &str, link: &str) -> feed_rs::model::Entry {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
            <rss version="2.0"><channel>
                <title>Test</title><link>https://example.com</link>
                <item>
                    <guid>{id}</guid>
                    <title>{title}</title>
                    <link>{link}</link>
                </item>
            </channel></rss>"#
        );
        feed_rs::parser::parse(xml.as_bytes())
            .unwrap()
            .entries
            .remove(0)
    }

    #[test]
    fn test_id_is_scoped_to_feed() {
        let entry = parse_rss("my-unique-id", "Title", "https://example.com/1");
        let article = entry_to_article(&entry, 42, 1000);
        assert_eq!(article.id, article_id(42, "my-unique-id"));
    }

    #[test]
    fn test_same_guid_in_two_feeds_gives_distinct_ids() {
        let entry = parse_rss("shared-guid", "Title", "https://example.com/1");
        let in_a = entry_to_article(&entry, 1, 0);
        let in_b = entry_to_article(&entry, 2, 0);
        assert_ne!(in_a.id, in_b.id);
    }

    #[test]
    fn test_title_extracted() {
        let entry = parse_rss("1", "Hello World", "https://example.com/1");
        let article = entry_to_article(&entry, 1, 0);
        assert_eq!(article.title, "Hello World");
    }

    #[test]
    fn test_url_from_first_link() {
        let entry = parse_rss("1", "T", "https://example.com/article");
        let article = entry_to_article(&entry, 1, 0);
        assert_eq!(article.url, "https://example.com/article");
    }

    #[test]
    fn test_feed_id_preserved() {
        let entry = parse_rss("1", "T", "https://example.com/");
        let article = entry_to_article(&entry, 999, 0);
        assert_eq!(article.feed_id, 999);
    }

    #[test]
    fn test_added_at_set_from_now_ts() {
        let entry = parse_rss("1", "T", "https://example.com/");
        let article = entry_to_article(&entry, 1, 12345);
        assert_eq!(article.added_at, 12345);
    }

    #[test]
    fn test_entry_without_date_is_dated_now() {
        // No <pubDate>: a 0 timestamp would be expired by the next cleanup,
        // then re-inserted as fresh, in a loop.
        let entry = parse_rss("1", "T", "https://example.com/");
        assert!(entry.updated.is_none() && entry.published.is_none());
        let article = entry_to_article(&entry, 1, 12345);
        assert_eq!(article.timestamp, 12345);
    }

    #[test]
    fn test_entry_date_is_kept() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
            <rss version="2.0"><channel>
                <title>T</title><link>https://example.com</link>
                <item><guid>1</guid><pubDate>Mon, 15 Jan 2024 00:00:00 GMT</pubDate></item>
            </channel></rss>"#;
        let entry = feed_rs::parser::parse(xml.as_bytes())
            .unwrap()
            .entries
            .remove(0);
        let article = entry_to_article(&entry, 1, 1_800_000_000);
        assert_eq!(article.timestamp, 1_705_276_800);
    }

    #[test]
    fn test_entry_timestamp_prefers_updated_over_published() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
            <feed xmlns="http://www.w3.org/2005/Atom">
                <title>T</title><id>urn:feed</id><updated>2024-01-16T00:00:00Z</updated>
                <entry>
                    <id>urn:entry</id><title>E</title>
                    <published>2024-01-15T00:00:00Z</published>
                    <updated>2024-01-16T00:00:00+02:00</updated>
                </entry>
            </feed>"#;
        let entry = feed_rs::parser::parse(xml.as_bytes())
            .unwrap()
            .entries
            .remove(0);
        // 2024-01-16T00:00:00+02:00 == 2024-01-15T22:00:00Z
        assert_eq!(entry_timestamp(&entry), Some(1_705_356_000));
    }

    #[test]
    fn test_no_title_gives_empty_string() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
            <rss version="2.0"><channel>
                <title>T</title><link>https://example.com</link>
                <item><guid>no-title</guid><link>https://example.com/x</link></item>
            </channel></rss>"#;
        let entry = feed_rs::parser::parse(xml.as_bytes())
            .unwrap()
            .entries
            .remove(0);
        let article = entry_to_article(&entry, 1, 0);
        assert_eq!(article.title, "");
    }
}
