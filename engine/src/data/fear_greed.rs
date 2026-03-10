//! The Crypto Fear & Greed index from alternative.me, with its full daily history.

use anyhow::{Context, Result};

use super::{Http, num};

pub async fn history(http: &Http) -> Result<Vec<(i64, f64, String)>> {
    let reply = http.json("https://api.alternative.me/fng/", &[("limit", "0".into())]).await?;
    let rows = reply["data"].as_array().context("Fear & Greed reply has no data")?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let seconds = num(&row["timestamp"])? as i64;
        let label = row["value_classification"].as_str().unwrap_or("").to_string();
        out.push((seconds.div_euclid(86_400), num(&row["value"])?, label));
    }
    Ok(out)
}
