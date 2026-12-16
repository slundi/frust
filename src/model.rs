use std::{collections::HashMap, num::NonZeroUsize};

use regex::RegexSet;
use rkyv::{Archive, Deserialize, Serialize};

use crate::{DEFAULT_HTTP_TIMEOUT, DEFAULT_RETRIEVE_SERVER_MEDIA};

#[derive(Debug, Clone)]
pub(crate) struct App {
    pub(crate) output: String,
    /// Public URL of `output` (e.g. `https://example.org/rss`), used to build
    /// the absolute channel links and `rel="self"` links of the exports.
    pub(crate) base_url: Option<String>,
    /// Private directory for the redb databases. Must not be served by the
    /// web server: it holds the subscription list, ETags and history.
    pub(crate) data_dir: String,
    /// Timeout in seconds
    pub(crate) timeout: u8,
    pub(crate) retrieve_media_server: bool,
    /// min refresh time in second
    pub(crate) min_refresh_time: i64,
    // https://stackoverflow.com/questions/22155130/
    /// Concurrent feed fetches; never 0, which would hang the run.
    pub(crate) workers: NonZeroUsize,
    /// List of filters, the u64 key is a XXH3 of the slug
    pub(crate) filters: HashMap<u64, Filter>,
    /// All groups, the key is a xxh3 of the slug
    pub(crate) groups: HashMap<u64, Group>,
    /// Article retention in days, when defined retention, they are not kept
    pub(crate) retention: u16,
    /// Download media assets (images, audio, video) to `media/<xxh3>.<ext>`
    pub(crate) media: bool,
    /// Maximum asset size in bytes to download (0 = no limit)
    pub(crate) media_max_size: u64,
    /// Mustache-style template injected before each article's content at export time (app-level default).
    pub(crate) enrichment_prepend: Option<String>,
    /// Mustache-style template injected after each article's content at export time (app-level default).
    pub(crate) enrichment_append: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        let output = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| ".".to_string());
        let workers = std::thread::available_parallelism().unwrap_or(NonZeroUsize::MIN);
        let data_dir = crate::utils::default_data_dir(
            std::env::var("XDG_STATE_HOME").ok().as_deref(),
            std::env::var("HOME").ok().as_deref(),
        )
        .display()
        .to_string();
        Self {
            output,
            base_url: None,
            data_dir,
            retrieve_media_server: DEFAULT_RETRIEVE_SERVER_MEDIA,
            timeout: DEFAULT_HTTP_TIMEOUT,
            min_refresh_time: 600,
            workers,
            filters: HashMap::new(),
            groups: HashMap::new(),
            retention: 0,
            media: false,
            media_max_size: 0,
            enrichment_prepend: None,
            enrichment_append: None,
        }
    }
}

/// A group allows you to produce a unique feed by aggregating the enumerated ones.
#[derive(Debug, Default, PartialEq, Clone)]
pub(crate) struct Group {
    pub(crate) title: String,
    pub(crate) slug: String,
    /// All feeds, the key is a xxh3 of the slug
    pub(crate) feeds: HashMap<u64, Feed>,
    /// Applied filter, from the first in the list to the last
    pub(crate) filters: Vec<u64>,
    /// Set this output file path if you want to aggregate the feeds in the group
    pub(crate) output: String,
    /// How the group's articles are split into files. For `Individual` and
    /// `Daily`, `output` without its extension is the destination directory.
    pub(crate) strategy: ExportStrategy,
    /// Article retention in days
    pub(crate) retention: u16,
    /// Download media assets (images, audio, video) to `media/<xxh3>.<ext>`
    pub(crate) media: bool,
    /// Maximum asset size in bytes to download (0 = no limit)
    pub(crate) media_max_size: u64,
    /// Mustache-style template injected before each article's content at export time (group-level default).
    pub(crate) enrichment_prepend: Option<String>,
    /// Mustache-style template injected after each article's content at export time (group-level default).
    pub(crate) enrichment_append: Option<String>,
}

/// `content_mode` of a feed, written in snake_case in the config file.
#[repr(u8)]
#[derive(Debug, PartialEq, Clone)]
pub(crate) enum ContentMode {
    /// Default content in the field
    Default,
    /// No content, only keep the title
    No,
    /// Keep title and summary
    Brief,
    /// Title and try to get the article content on the page because some sites
    /// are forcing you to click on the feed to visit their website
    Force,
    /// Title and only keep the links on the page, may be useful for
    /// downloadable stuffs
    LinksOnly,
}

impl std::str::FromStr for ContentMode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "default" => Ok(Self::Default),
            "no" => Ok(Self::No),
            "brief" => Ok(Self::Brief),
            "force" => Ok(Self::Force),
            "links_only" => Ok(Self::LinksOnly),
            other => Err(format!(
                "unknown content_mode '{other}', expected one of: default, no, brief, force, links_only"
            )),
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub(crate) struct Feed {
    pub(crate) title: String,
    /// Unique and URL usable string to identify the feed
    pub(crate) slug: String,
    pub(crate) url: String,
    pub(crate) page_url: String,
    pub(crate) content_mode: ContentMode,
    /// CSS selector
    pub(crate) selector: Option<String>,
    // pub(crate) produces: ["HTML", "PDF"]
    // /// Identify group by its hash
    // pub(crate) group: Option<u64>,
    /// Applied filter, from the first in the list to the last
    pub(crate) filters: Vec<u64>,
    /// Article retention in days
    pub(crate) retention: u16,
    /// Download media assets (images, audio, video) to `media/<xxh3>.<ext>`
    pub(crate) media: bool,
    /// Maximum asset size in bytes to download (0 = no limit)
    pub(crate) media_max_size: u64,
    /// Mustache-style template injected before each article's content at export time.
    /// Available variables: {{feed.title}}, {{feed.url}}, {{feed.slug}}, {{feed.page_url}},
    /// {{article.title}}, {{article.url}}, {{article.id}}
    pub(crate) enrichment_prepend: Option<String>,
    /// Mustache-style template injected after each article's content at export time.
    pub(crate) enrichment_append: Option<String>,
}

/// Filter structure. The name is not kept because it is only used during filter loading in order to help the user to find errors quickly.
#[derive(Debug, Clone)]
pub(crate) struct Filter {
    /// Text or regex.
    ///
    /// If `expressions=["Elon Musk", "Tesla"]`, it will search the exact `Elon Musk` then `Tesla`. It will not be `Elon`, `Musk` and `Tesla`.
    pub(crate) expressions: Vec<String>,
    pub(crate) regexes: RegexSet,
    /// list of regex to match
    pub(crate) is_regex: bool,
    /// if all sentences and regexes must match, default `false
    pub(crate) must_match_all: bool,
    // scopes
    pub(crate) filter_in_title: bool,
    pub(crate) filter_in_summary: bool,
    pub(crate) filter_in_content: bool,
    /// `true` to only keep article matching otherwise `false` to exclude
    pub(crate) keep: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            expressions: Vec::new(),
            is_regex: false,
            must_match_all: false,
            filter_in_title: true,
            filter_in_summary: true,
            filter_in_content: true,
            regexes: RegexSet::empty(),
            keep: false,
        }
    }
}

#[derive(Archive, Deserialize, Serialize, Debug, Clone)]
pub(crate) struct Article {
    /// Hash XXH3 of the original URL or GUID to identify uniqueness
    pub(crate) id: u64,
    /// Hash of the feed it belongs to
    pub(crate) feed_id: u64,
    pub(crate) title: String,
    /// The link to the original article
    pub(crate) url: String,
    /// Content converted to Markdown
    pub(crate) content: String,
    /// Summary or snippet
    pub(crate) summary: Option<String>,
    /// Date from the feed (published or updated)
    pub(crate) timestamp: i64,
    /// Date when the article was first seen by frust
    pub(crate) added_at: i64,
    /// List of media/enclosures (images, podcasts)
    pub(crate) enclosures: Vec<Enclosure>,
}

#[derive(Archive, Deserialize, Serialize, Debug, Clone)]
pub(crate) struct Enclosure {
    pub(crate) url: String,
    pub(crate) mime_type: String,
    pub(crate) length: Option<u64>,
}

#[derive(Archive, Deserialize, Serialize, Debug, Clone)]
// rkyv needs this to handle byte alignment and validation
pub(crate) struct FeedState {
    pub(crate) last_etag: Option<String>,
    // rkyv works best with fixed-size types or its own primitives
    // We store timestamp as i64 (seconds) for easier serialization
    pub(crate) last_check_ts: Option<i64>,
    pub(crate) last_modified_ts: Option<i64>,
    pub(crate) last_http_status: Option<u16>,
}

/// `strategy` of a group, written in snake_case in the config file.
#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub(crate) enum ExportStrategy {
    /// One file containing all articles of the group (Ideal for EPUB/RSS)
    #[default]
    Monolithic,
    /// One file per article (Ideal for Markdown/Knowledge bases)
    Individual,
    /// One file per day (Good compromise for Journaling)
    Daily,
}

impl ExportStrategy {
    /// Output extensions whose exporter can split a group into several files.
    pub(crate) const SPLITTABLE_EXTENSIONS: &[&str] = &["md", "json"];

    /// Whether the group is written as a single file (`true`) or as a
    /// directory of files (`false`).
    pub(crate) fn is_single_file(self) -> bool {
        self == Self::Monolithic
    }
}

impl std::str::FromStr for ExportStrategy {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "monolithic" => Ok(Self::Monolithic),
            "individual" => Ok(Self::Individual),
            "daily" => Ok(Self::Daily),
            other => Err(format!(
                "unknown strategy '{other}', expected one of: monolithic, individual, daily"
            )),
        }
    }
}

/// Feed-level enrichment context carried to exporters at runtime (not stored).
/// Templates may reference: {{feed.title}}, {{feed.url}}, {{feed.slug}},
/// {{feed.page_url}}, {{article.title}}, {{article.url}}, {{article.id}}
pub(crate) struct Enrichment {
    pub(crate) feed_title: String,
    pub(crate) feed_url: String,
    pub(crate) feed_slug: String,
    pub(crate) feed_page_url: String,
    /// Template injected before the article body.
    pub(crate) prepend: Option<String>,
    /// Template injected after the article body.
    pub(crate) append: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::ExportStrategy;

    #[test]
    fn test_export_strategy_parses_config_values() {
        assert_eq!("monolithic".parse(), Ok(ExportStrategy::Monolithic));
        assert_eq!("individual".parse(), Ok(ExportStrategy::Individual));
        assert_eq!("daily".parse(), Ok(ExportStrategy::Daily));
    }

    #[test]
    fn test_export_strategy_rejects_unknown_value() {
        let error = "weekly".parse::<ExportStrategy>().unwrap_err();
        assert!(error.contains("unknown strategy 'weekly'"), "{error}");
    }

    #[test]
    fn test_export_strategy_defaults_to_monolithic() {
        assert_eq!(ExportStrategy::default(), ExportStrategy::Monolithic);
        assert!(ExportStrategy::Monolithic.is_single_file());
        assert!(!ExportStrategy::Individual.is_single_file());
        assert!(!ExportStrategy::Daily.is_single_file());
    }
}
