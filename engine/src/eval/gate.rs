//! The log of every accuracy experiment, kept or rejected.

use anyhow::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::store::Store;
use crate::util::{iso_ms, now_ms};

/// One idea tested against the current model on the same past forecasts.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct Experiment {
    pub run_at: String,
    pub name: String,
    /// "up", "beat" or "range".
    pub target: String,
    #[ts(type = "number")]
    pub horizon: i64,
    #[ts(type = "number")]
    pub rows: i64,
    pub base_loss: f64,
    pub new_loss: f64,
    /// Loss saved by the new idea, with its 95% interval.
    pub gain: f64,
    pub gain_low: f64,
    pub gain_high: f64,
    pub base_accuracy: f64,
    pub new_accuracy: f64,
    /// Kept only when the whole interval is above zero.
    pub passed: bool,
    pub note: String,
}

pub fn log(store: &Store, e: &Experiment) -> Result<()> {
    store.lock().execute(
        "INSERT INTO experiments(run_at,name,target,horizon,rows,base_loss,new_loss,gain,
            gain_low,gain_high,base_accuracy,new_accuracy,passed,note)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
        params![
            now_ms(),
            e.name,
            e.target,
            e.horizon,
            e.rows,
            e.base_loss,
            e.new_loss,
            e.gain,
            e.gain_low,
            e.gain_high,
            e.base_accuracy,
            e.new_accuracy,
            e.passed,
            e.note
        ],
    )?;
    Ok(())
}

pub fn list(store: &Store) -> Result<Vec<Experiment>> {
    let conn = store.lock();
    let mut q = conn.prepare_cached(
        "SELECT run_at,name,target,horizon,rows,base_loss,new_loss,gain,gain_low,gain_high,
            base_accuracy,new_accuracy,passed,note FROM experiments ORDER BY id",
    )?;
    let rows = q.query_map([], |r| {
        Ok(Experiment {
            run_at: iso_ms(r.get(0)?),
            name: r.get(1)?,
            target: r.get(2)?,
            horizon: r.get(3)?,
            rows: r.get(4)?,
            base_loss: r.get(5)?,
            new_loss: r.get(6)?,
            gain: r.get(7)?,
            gain_low: r.get(8)?,
            gain_high: r.get(9)?,
            base_accuracy: r.get(10)?,
            new_accuracy: r.get(11)?,
            passed: r.get(12)?,
            note: r.get(13)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
