//! Headlines from five crypto news feeds.

use anyhow::Result;

use super::Http;

pub const FEEDS: [(&str, &str); 5] = [
    ("CoinTelegraph", "https://cointelegraph.com/rss"),
    ("CoinDesk", "https://www.coindesk.com/arc/outboundfeeds/rss/"),
    ("Decrypt", "https://decrypt.co/feed"),
    ("Bitcoin.com", "https://news.bitcoin.com/feed/"),
    ("CryptoSlate", "https://cryptoslate.com/feed/"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Headline {
    pub source: String,
    pub title: String,
    pub summary: String,
    pub url: String,
    /// Publication time in ms.
    pub published: i64,
}

/// Plain text from a feed's HTML: no tags, no codes, single spaces.
pub fn plain_text(html: &str, limit: usize) -> String {
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    for (code, plain) in [
        ("&nbsp;", " "),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&#039;", "'"),
        ("&apos;", "'"),
        ("&#8216;", "\u{2018}"),
        ("&#8217;", "\u{2019}"),
        ("&#8220;", "\u{201c}"),
        ("&#8221;", "\u{201d}"),
        ("&#8230;", "\u{2026}"),
        ("&hellip;", "\u{2026}"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ] {
        text = text.replace(code, plain);
    }
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= limit {
        return clean;
    }
    let cut: String = clean.chars().take(limit).collect();
    let end = cut.rfind(' ').unwrap_or(cut.len());
    format!("{}\u{2026}", cut[..end].trim_end())
}

pub fn parse(source: &str, body: &str) -> Result<Vec<Headline>> {
    let feed = feed_rs::parser::parse(body.as_bytes())?;
    Ok(feed
        .entries
        .into_iter()
        .filter_map(|e| {
            let published = e.published.or(e.updated)?.timestamp().as_millisecond();
            let url = e.links.into_iter().map(|l| l.href).find(|h| is_web_address(h))?;
            let title = plain_text(&e.title?.content, 300);
            let summary = e.summary.map(|s| s.content).unwrap_or_default();
            let summary = plain_text(without_footer(&plain_text(&summary, usize::MAX)), 500);
            (!title.is_empty()).then(|| Headline {
                source: source.into(),
                title,
                summary,
                url,
                published,
            })
        })
        .collect())
}

/// The text before the advert that some feeds add to every summary.
fn without_footer(summary: &str) -> &str {
    ["Read the full story on ", "The post "]
        .iter()
        .filter_map(|start| summary.rfind(start))
        .filter(|&at| at > 0 && summary[at..].chars().count() < 400)
        .filter(|&at| !summary[at..].starts_with("The post ") || summary[at..].contains(" appeared first on "))
        .min()
        .map_or(summary, |at| summary[..at].trim_end())
}

/// Links are shown in the app, so only ordinary web addresses are accepted.
fn is_web_address(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// One result per feed, so a broken feed never hides the others.
pub async fn fetch_all(http: &Http) -> Vec<(&'static str, Result<Vec<Headline>>)> {
    let mut jobs = tokio::task::JoinSet::new();
    for (source, url) in FEEDS {
        let http = http.clone();
        jobs.spawn(async move {
            let result = async { parse(source, &http.text_once(url, &[]).await?) }.await;
            (source, result)
        });
    }
    jobs.join_all().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_feed_and_cleans_it() {
        let xml = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>t</title>
            <item><title>Bitcoin &amp; Ether rise</title><link>https://example.com/a</link>
            <description><![CDATA[<p>Prices <b>rose</b>&nbsp;today.</p>]]></description>
            <pubDate>Mon, 14 Dec 2026 10:00:00 +0000</pubDate></item>
            <item><title>Bad link</title><link>javascript:alert(1)</link>
            <pubDate>Mon, 14 Dec 2026 10:00:00 +0000</pubDate></item>
            <item><title>No date</title><link>https://example.com/b</link></item>
            </channel></rss>"#;
        let items = parse("Test", xml).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Bitcoin & Ether rise");
        assert_eq!(items[0].summary, "Prices rose today.");
        assert_eq!(crate::util::iso_ms(items[0].published), "2026-12-14T10:00:00Z");
    }

    #[test]
    fn adverts_at_the_end_are_dropped() {
        assert_eq!(without_footer("Prices rose. Read the full story on X Get our letter"), "Prices rose.");
        assert_eq!(without_footer("Prices rose. The post Prices rose appeared first on X."), "Prices rose.");
        assert_eq!(without_footer("He shared it. The post was deleted."), "He shared it. The post was deleted.");
    }

    #[test]
    fn long_text_is_cut_at_a_word() {
        assert_eq!(plain_text("one two three four", 9), "one two\u{2026}");
        assert_eq!(plain_text("short", 9), "short");
    }
}
