//! Possible futures: simulated price paths that fit the forecast range day by day.

use super::range::Horizon;
use crate::rng::Rng;

/// Simulates `count` paths of log returns, one value per day.
///
/// Each path strings together short runs of real past moves, so calm spells, streaks and
/// shocks look like the real market. Every day is then lined up with the forecast range, so
/// 80% of the paths sit inside the 80% range on every single day.
pub fn simulate(
    shapes: &[Horizon],
    sigmas: &[f64],
    past: &[Vec<f64>],
    count: usize,
    seed: u32,
) -> Vec<Vec<f64>> {
    let days = sigmas.len();
    let usable: Vec<&Vec<f64>> = past.iter().filter(|p| p.len() > 60).collect();
    if usable.is_empty() {
        return vec![];
    }
    let mut rng = Rng::new(seed);
    // Extra variance each day adds on top of the day before.
    let daily: Vec<f64> = (0..days)
        .map(|i| {
            let before = if i == 0 { 0.0 } else { sigmas[i - 1].powi(2) };
            (sigmas[i].powi(2) - before).max(0.1 * sigmas[0].powi(2)).sqrt()
        })
        .collect();
    let mut paths: Vec<Vec<f64>> = (0..count)
        .map(|_| {
            let mut total = 0.0;
            let (mut series, mut at) = (usable[0], 0usize);
            (0..days)
                .map(|i| {
                    // Start a new run about once a week, or when the past runs out.
                    if i == 0 || at + 1 >= series.len() || rng.unit() < 1.0 / 7.0 {
                        series = usable[rng.below(usable.len())];
                        at = rng.below(series.len());
                    } else {
                        at += 1;
                    }
                    total += series[at] * daily[i];
                    total
                })
                .collect()
        })
        .collect();

    let mut order: Vec<usize> = (0..count).collect();
    for day in 0..days {
        order.sort_unstable_by(|&a, &b| paths[a][day].total_cmp(&paths[b][day]));
        for (rank, &p) in order.iter().enumerate() {
            let q = (rank as f64 + 0.5) / count as f64;
            paths[p][day] = shapes[day].quantile(q) * sigmas[day];
        }
    }
    paths
}

/// Three ordinary paths that end low, in the middle and high (about 20%, 50% and 80% of the
/// way up). Paths with unusually wild or quiet days are passed over.
pub fn examples(paths: &[Vec<f64>]) -> Vec<Vec<f64>> {
    if paths.is_empty() {
        return vec![];
    }
    let last = paths[0].len() - 1;
    let mut order: Vec<usize> = (0..paths.len()).collect();
    order.sort_unstable_by(|&a, &b| paths[a][last].total_cmp(&paths[b][last]));
    let wildness: Vec<f64> =
        paths.iter().map(|p| p.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum()).collect();
    let mut sorted = wildness.clone();
    sorted.sort_unstable_by(f64::total_cmp);
    let usual = sorted[sorted.len() / 2];
    let reach = paths.len() / 25;
    [0.2, 0.5, 0.8]
        .iter()
        .filter_map(|q| {
            let middle = (q * last_index(paths) as f64) as usize;
            let nearby = &order[middle.saturating_sub(reach)..=(middle + reach).min(last_index(paths))];
            let distance = |p: &usize| (wildness[*p] - usual).abs();
            nearby.iter().min_by(|a, b| distance(a).total_cmp(&distance(b)))
        })
        .map(|&p| paths[p].clone())
        .collect()
}

fn last_index(paths: &[Vec<f64>]) -> usize {
    paths.len() - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::range::INPUTS;

    #[test]
    fn paths_fill_the_range_exactly() {
        let mut rng = Rng::new(3);
        let mut moves: Vec<f64> = (0..5000).map(|_| rng.unit() * 2.0 - 1.0).collect();
        moves.sort_unstable_by(f64::total_cmp);
        let shapes: Vec<Horizon> = (1..=10)
            .map(|h| Horizon { h, weights: [0.0; INPUTS], moves: moves.clone() })
            .collect();
        let sigmas: Vec<f64> = (1..=10).map(|h| 0.03 * (h as f64).sqrt()).collect();
        let past: Vec<Vec<f64>> =
            (0..3).map(|_| (0..400).map(|_| rng.unit() - 0.5).collect()).collect();
        let paths = simulate(&shapes, &sigmas, &past, 1000, 9);
        assert_eq!(paths.len(), 1000);
        for day in 0..10 {
            let (lo, hi) = (shapes[day].quantile(0.1), shapes[day].quantile(0.9));
            let inside = paths
                .iter()
                .filter(|p| p[day] >= lo * sigmas[day] && p[day] <= hi * sigmas[day])
                .count();
            assert!((798..=802).contains(&inside), "day {day}: {inside}");
        }
        let three = examples(&paths);
        assert!(three[0][9] < three[1][9] && three[1][9] < three[2][9]);
    }
}
