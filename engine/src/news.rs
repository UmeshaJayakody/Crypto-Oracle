//! Saved headlines, the coins they mention, and the scores Claude Code gives them.

use anyhow::{Result, ensure};
use rusqlite::{Row, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::coins::known;
use crate::data::rss::Headline;
use crate::store::Store;
use crate::util::{iso_ms, now_ms};

/// Tag for news about the whole market instead of one coin.
pub const MARKET: &str = "market";

const MARKET_WORDS: [&str; 16] = [
    "crypto",
    "cryptocurrency",
    "cryptocurrencies",
    "market",
    "markets",
    "regulation",
    "regulators",
    "sec",
    "etf",
    "etfs",
    "fed",
    "federal reserve",
    "inflation",
    "stablecoin",
    "stablecoins",
    "altcoins",
];

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct NewsScore {
    /// -1 (very bad for the price) to +1 (very good).
    pub score: f64,
    /// "short" (days), "medium" (weeks) or "long" (months).
    pub horizon: String,
    pub reason: String,
    /// Which Claude model gave the score.
    pub model: String,
    pub scored_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct NewsItem {
    #[ts(type = "number")]
    pub id: i64,
    pub source: String,
    pub title: String,
    pub summary: String,
    pub url: String,
    pub published: String,
    /// CoinGecko ids, plus "market" for market-wide news.
    pub coins: Vec<String>,
    pub score: Option<NewsScore>,
}

/// Coins named in a text, matching whole words only ("sol" must not match "solution").
pub fn tags(text: &str) -> Vec<&'static str> {
    let mut words = String::from(" ");
    for c in text.chars() {
        if c.is_alphanumeric() {
            words.extend(c.to_lowercase());
        } else if !words.ends_with(' ') {
            words.push(' ');
        }
    }
    words.push(' ');
    let has = |word: &&str| words.contains(&format!(" {word} "));
    let mut out: Vec<&str> =
        known().filter(|c| c.keywords.iter().any(|k| has(&k))).map(|c| c.id).collect();
    if MARKET_WORDS.iter().any(|w| has(&w)) {
        out.push(MARKET);
    }
    out
}

/// Saves new headlines and returns how many there were. Known links are skipped.
pub fn save(store: &Store, items: &[Headline]) -> Result<usize> {
    let mut conn = store.lock();
    let tx = conn.transaction()?;
    let mut added = 0;
    {
        let mut q = tx.prepare_cached(
            "INSERT OR IGNORE INTO news(url,source,title,summary,published,fetched,coins)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
        )?;
        let now = now_ms();
        for h in items {
            let coins = tags(&format!("{} {}", h.title, h.summary)).join(",");
            // A feed with a wrong clock must not pin its news to the top.
            let published = h.published.min(now);
            added += q.execute(params![h.url, h.source, h.title, h.summary, published, now, coins])?;
        }
    }
    tx.commit()?;
    Ok(added)
}

const COLUMNS: &str = "n.id,n.source,n.title,n.summary,n.url,n.published,n.coins,
    s.score,s.horizon,s.reason,s.model,s.scored_at";

fn item(r: &Row) -> rusqlite::Result<NewsItem> {
    let coins: String = r.get(6)?;
    let score: Option<f64> = r.get(7)?;
    Ok(NewsItem {
        id: r.get(0)?,
        source: r.get(1)?,
        title: r.get(2)?,
        summary: r.get(3)?,
        url: r.get(4)?,
        published: iso_ms(r.get(5)?),
        coins: coins.split(',').filter(|c| !c.is_empty()).map(String::from).collect(),
        score: match score {
            Some(score) => Some(NewsScore {
                score,
                horizon: r.get(8)?,
                reason: r.get(9)?,
                model: r.get(10)?,
                scored_at: iso_ms(r.get(11)?),
            }),
            None => None,
        },
    })
}

/// Newest first. With `coin`, only news about that coin or the whole market.
pub fn recent(store: &Store, coin: Option<&str>, hours: i64, limit: usize) -> Result<Vec<NewsItem>> {
    let conn = store.lock();
    let mut q = conn.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM news n LEFT JOIN news_scores s ON s.news_id=n.id
         WHERE n.published>=?1 AND (?2 IS NULL OR instr(','||n.coins||',', ','||?2||',')>0
               OR instr(','||n.coins||',', ',{MARKET},')>0)
         ORDER BY n.published DESC, n.id DESC LIMIT ?3"
    ))?;
    let rows = q.query_map(params![now_ms() - hours * 3_600_000, coin, limit as i64], item)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Headlines of the last `hours` that Claude has not read yet, newest first.
pub fn unscored(store: &Store, hours: i64, limit: usize) -> Result<Vec<NewsItem>> {
    let conn = store.lock();
    let mut q = conn.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM news n LEFT JOIN news_scores s ON s.news_id=n.id
         WHERE s.news_id IS NULL AND n.published>=?1 AND n.coins<>''
         ORDER BY n.published DESC, n.id DESC LIMIT ?2"
    ))?;
    let rows = q.query_map(params![now_ms() - hours * 3_600_000, limit as i64], item)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// One score as Claude sends it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewScore {
    pub news_id: i64,
    pub score: f64,
    pub horizon: String,
    pub reason: String,
}

/// Checks and saves scores. A headline keeps its first score, so later knowledge of what the
/// price did can never creep in.
pub fn save_scores(store: &Store, model: &str, scores: &[NewScore]) -> Result<usize> {
    let model = model.trim();
    ensure!((1..=60).contains(&model.chars().count()), "the model name must have 1 to 60 letters");
    for s in scores {
        ensure!(
            s.score.is_finite() && (-1.0..=1.0).contains(&s.score),
            "news {}: the score must be between -1 and 1",
            s.news_id
        );
        ensure!(
            matches!(s.horizon.as_str(), "short" | "medium" | "long"),
            "news {}: the horizon must be short, medium or long",
            s.news_id
        );
        ensure!(
            (3..=300).contains(&s.reason.trim().chars().count()),
            "news {}: the reason must have 3 to 300 letters",
            s.news_id
        );
    }
    let mut conn = store.lock();
    let tx = conn.transaction()?;
    let mut saved = 0;
    for s in scores {
        saved += tx.execute(
            "INSERT OR IGNORE INTO news_scores(news_id,score,horizon,reason,model,scored_at)
             SELECT id,?2,?3,?4,?5,?6 FROM news WHERE id=?1",
            params![s.news_id, s.score, s.horizon, s.reason.trim(), model, now_ms()],
        )?;
    }
    tx.commit()?;
    Ok(saved)
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct NewsCounts {
    #[ts(type = "number")]
    pub headlines: i64,
    #[ts(type = "number")]
    pub scored: i64,
    pub last_scored: Option<String>,
}

pub fn counts(store: &Store) -> Result<NewsCounts> {
    Ok(store.lock().query_row(
        "SELECT (SELECT COUNT(*) FROM news), COUNT(*), MAX(scored_at) FROM news_scores",
        [],
        |r| {
            Ok(NewsCounts {
                headlines: r.get(0)?,
                scored: r.get(1)?,
                last_scored: r.get::<_, Option<i64>>(2)?.map(iso_ms),
            })
        },
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headline(url: &str, title: &str) -> Headline {
        Headline {
            source: "Test".into(),
            title: title.into(),
            summary: String::new(),
            url: url.into(),
            published: now_ms() - 60_000,
        }
    }

    #[test]
    fn tags_match_whole_words_only() {
        assert_eq!(tags("Bitcoin (BTC) and Ether rise"), ["bitcoin", "ethereum"]);
        assert!(tags("A solution linked to canada, methods and dots").is_empty());
        assert_eq!(tags("Shiba Inu, SOL."), ["solana", "shiba-inu"]);
        assert_eq!(tags("SEC delays its decision"), [MARKET]);
    }

    #[test]
    fn scores_are_checked_and_kept_first_come() {
        let store = Store::in_memory().unwrap();
        let items = [headline("https://a", "Bitcoin up"), headline("https://b", "Solana down")];
        assert_eq!(save(&store, &items).unwrap(), 2);
        assert_eq!(save(&store, &items).unwrap(), 0);
        let open = unscored(&store, 24, 10).unwrap();
        assert_eq!(open.len(), 2);
        let score = |id: i64, score: f64| NewScore {
            news_id: id,
            score,
            horizon: "short".into(),
            reason: "good news".into(),
        };
        assert!(save_scores(&store, "claude", &[score(open[0].id, 1.5)]).is_err());
        assert!(save_scores(&store, "claude", &[score(open[0].id, f64::NAN)]).is_err());
        assert_eq!(save_scores(&store, "claude", &[score(open[0].id, 0.5)]).unwrap(), 1);
        assert_eq!(save_scores(&store, "claude", &[score(open[0].id, -0.5)]).unwrap(), 0);
        assert_eq!(save_scores(&store, "claude", &[score(9_999, 0.5)]).unwrap(), 0);
        assert_eq!(unscored(&store, 24, 10).unwrap().len(), 1);
        let shown = recent(&store, Some("solana"), 24, 10).unwrap();
        assert_eq!(shown.len(), 1);
        let all = recent(&store, None, 24, 10).unwrap();
        assert_eq!(all.iter().filter_map(|n| n.score.as_ref()).next().unwrap().score, 0.5);
        assert_eq!(counts(&store).unwrap().scored, 1);
    }
}
