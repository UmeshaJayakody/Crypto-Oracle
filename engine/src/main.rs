//! Crypto Oracle: one program that downloads prices, measures the model, serves the app and
//! connects to Claude Code.

mod api;
mod coins;
mod data;
mod eval;
mod features;
mod forecast;
mod ledger;
mod market;
mod mcp;
mod model;
mod news;
mod problem;
mod rng;
mod service;
mod settings;
mod store;
#[cfg(test)]
mod testing;
mod types;
mod util;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

use crate::forecast::{Confidence, Engine, MODEL};

#[derive(Parser)]
#[command(name = "oracle", about = "Measured crypto forecasts", version)]
struct Cli {
    /// Database file (default: data/oracle.db in the project)
    #[arg(long, global = true, env = "ORACLE_DB")]
    db: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start the app on http://localhost:8000
    Serve {
        #[arg(long, default_value_t = 8000)]
        port: u16,
        /// Open the browser as well
        #[arg(long)]
        open: bool,
    },
    /// Download new prices, funding rates and Fear & Greed
    Sync,
    /// Measure the model on past data it had not seen
    Backtest,
    /// Show the forecast for one coin, for example: oracle forecast BTC
    Forecast { coin: String },
    /// Answer Claude Code over stdin and stdout (started by Claude Code from .mcp.json)
    Mcp,
    /// Refresh the TypeScript types the pages use
    #[command(hide = true)]
    Types,
    /// Test one idea against the current model and log the result: tree-seeds, more-coins or
    /// trend-rule
    #[command(hide = true)]
    Experiment { name: String },
}

/// The project's data folder, wherever the program was started from.
fn default_db() -> PathBuf {
    let start = std::env::current_exe().ok();
    let root = start
        .iter()
        .flat_map(|p| p.ancestors())
        .find(|p| p.join("engine").join("Cargo.toml").exists());
    match root {
        Some(root) => root.join("data").join("oracle.db"),
        None => PathBuf::from("data").join("oracle.db"),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    // Logs go to stderr, because the Claude connector needs stdout for itself.
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("ORACLE_LOG")
                .unwrap_or_else(|_| "oracle=info".into()),
        )
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    // Two processor threads stay free, so the computer remains usable during training.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    rayon::ThreadPoolBuilder::new().num_threads(threads.saturating_sub(2).max(1)).build_global()?;

    let store = Arc::new(store::Store::open(&cli.db.unwrap_or_else(default_db))?);
    let started = Instant::now();
    match cli.command {
        Command::Serve { port, open } => {
            api::serve(service::App::open(store)?, port, open).await?;
        }
        Command::Mcp => {
            mcp::run(service::App::open(store)?).await?;
        }
        Command::Types => {
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(types::FILE);
            std::fs::write(&file, types::typescript())?;
            println!("Wrote {}", file.display());
        }
        Command::Sync => {
            let report = data::sync(&store, &data::Http::new()?, &coins::CORE).await?;
            println!(
                "Saved {} candles, {} funding rates, {} Fear & Greed days, {} days of hourly volatility \
                 and {} days of open interest in {:.0}s.",
                report.candles,
                report.funding,
                report.fear_greed,
                report.hourly,
                report.positioning,
                started.elapsed().as_secs_f64()
            );
            for p in &report.problems {
                println!("  problem: {p}");
            }
        }
        Command::Backtest => {
            let m = market::Market::load(&store, &coins::CORE)?;
            let rows = features::Rows::build(&m);
            let report = eval::report::backtest(&m, &rows, MODEL);
            eval::report::print(&report);
            store.save_document("backtest", &serde_json::to_string(&report)?)?;
            println!("\nDone in {:.0}s.", started.elapsed().as_secs_f64());
        }
        Command::Experiment { name } => {
            use eval::experiment::{EXTRA_PAIRS, run_named};
            if name == "hourly-volatility" {
                // The hourly candles come with the normal download.
                data::sync(&store, &data::Http::new()?, &coins::CORE).await?;
            }
            let m = market::Market::load(&store, &coins::CORE)?;
            let other = if name == "more-coins" || name == "other-coins" {
                let report = data::sync_pairs(&store, &data::Http::new()?, &EXTRA_PAIRS).await?;
                println!("Saved {} candles for the extra coins.", report.candles);
                for p in report.problems.iter().filter(|p| !p.contains("funding")) {
                    println!("  problem: {p}");
                }
                let mut pairs: Vec<&str> = coins::CORE.iter().map(|c| c.pair).collect();
                for p in EXTRA_PAIRS {
                    if store.last_candle_day(p)?.is_some() {
                        pairs.push(p);
                    }
                }
                let mut wide = market::Market::load_pairs(&store, &pairs)?;
                let (days, label) = (wide.days, |i: usize| util::day_label(market::BASE_DAY + i as i64));
                for c in wide.coins.iter_mut().skip(coins::CORE.len()) {
                    let cut = c.end_at_first_gap();
                    let ended = c.last + 1 < days;
                    println!(
                        "  {:<10} {} to {}{}",
                        c.symbol,
                        label(c.first),
                        label(c.last),
                        if cut { " (cut at a gap)" } else if ended { " (ended)" } else { "" }
                    );
                }
                Some(wide)
            } else {
                None
            };
            if let ("other-coins", Some(wide)) = (name.as_str(), &other) {
                for line in eval::experiment::other_coins(&m, wide) {
                    println!("{line}");
                }
                println!("\nDone in {:.0}s.", started.elapsed().as_secs_f64());
                return Ok(());
            }
            for e in run_named(&store, &name, &m, other.as_ref())? {
                println!(
                    "{:<36} {:>4} {:>2}d  rows {:>6}  loss {:.5} -> {:.5}  gain {:+.5} [{:+.5} .. {:+.5}]  hit {:.1}% -> {:.1}%  {}",
                    e.name,
                    e.target,
                    e.horizon,
                    e.rows,
                    e.base_loss,
                    e.new_loss,
                    e.gain,
                    e.gain_low,
                    e.gain_high,
                    100.0 * e.base_accuracy,
                    100.0 * e.new_accuracy,
                    if e.passed { "KEPT" } else { "rejected" }
                );
            }
            println!("\nDone in {:.0}s.", started.elapsed().as_secs_f64());
        }
        Command::Forecast { coin } => {
            let def = coins::lookup(&coin).with_context(|| format!("unknown coin: {coin}"))?;
            let Some(doc) = store.document("backtest")? else {
                bail!("run `oracle backtest` first, so the forecast can show a real track record");
            };
            let engine = Engine::train(&store, &serde_json::from_str(&doc.body)?)?;
            let all = engine.all()?;
            let f = all.iter().find(|f| f.pair == def.pair).context("this coin is not tested")?;
            print_forecast(f);
            println!("\nDone in {:.1}s.", started.elapsed().as_secs_f64());
        }
    }
    Ok(())
}

fn print_forecast(f: &forecast::CoinForecast) {
    println!("{} ({}), close of {} UTC: ${}", f.name, f.ticker, f.as_of, f.price);
    println!(
        "Expected next-day move: {:.1}% (usual {:.1}%, {})",
        f.volatility.next_day_pct, f.volatility.usual_pct, f.volatility.mood
    );
    let d = &f.direction;
    let call = match d.confidence {
        Confidence::None => "no clear call",
        _ if d.chance > 0.5 => "UP",
        _ => "DOWN",
    };
    println!("Next day: {call}, chance of up {:.1}% ({:?})", 100.0 * d.chance, d.confidence);
    for x in &f.drivers {
        println!("    {:+5.2} points  {}", x.points, x.name);
    }
    for s in &f.strength {
        println!(
            "Beats the median coin over {:>2}d: {:.1}% ({:?})",
            s.horizon,
            100.0 * s.chance,
            s.confidence
        );
    }
    for r in f.range.iter().filter(|r| [1, 3, 7, 14, 21, 30].contains(&r.day)) {
        println!(
            "  day {:>2} {}  80%: {:.6} .. {:.6}   50%: {:.6} .. {:.6}   middle {:.6}",
            r.day, r.date, r.low80, r.high80, r.low50, r.high50, r.middle
        );
    }
}
