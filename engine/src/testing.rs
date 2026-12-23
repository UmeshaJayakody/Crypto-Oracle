//! Made-up markets for tests, so the tests need no internet and no saved prices.

use crate::market::{Coin, Market};
use crate::rng::Rng;

fn gauss(rng: &mut Rng) -> f64 {
    (0..12).map(|_| rng.unit()).sum::<f64>() - 6.0
}

/// Random-walk coins that share a common market move.
/// `echo` carries part of each day's own move into the next day (0 = unpredictable).
pub fn random_market(coins: usize, days: usize, seed: u32, echo: f64) -> Market {
    let mut rng = Rng::new(seed);
    let common: Vec<f64> = (0..days).map(|_| 0.02 * gauss(&mut rng)).collect();
    let coins = (0..coins)
        .map(|i| {
            let first = i * 3;
            let nan = || vec![f64::NAN; days];
            let mut c = Coin {
                symbol: format!("COIN{i}"),
                first,
                last: days - 1,
                open: nan(),
                high: nan(),
                low: nan(),
                close: nan(),
                volume: nan(),
                quote_volume: nan(),
                taker_base: nan(),
                funding: nan(),
                lr: nan(),
                gk: nan(),
                range_var: nan(),
            };
            let (mut price, mut last_move) = (100.0, 0.0);
            for d in first..days {
                let step = echo * last_move + common[d] + 0.02 * gauss(&mut rng);
                let open = price;
                price *= step.exp();
                c.open[d] = open;
                c.close[d] = price;
                c.high[d] = open.max(price) * (1.0 + 0.01 * rng.unit());
                c.low[d] = open.min(price) * (1.0 - 0.01 * rng.unit());
                c.volume[d] = 1000.0 * (0.5 + rng.unit());
                c.quote_volume[d] = c.volume[d] * price;
                c.taker_base[d] = c.volume[d] * (0.4 + 0.2 * rng.unit());
                c.funding[d] = rng.unit();
                last_move = step;
            }
            c.derive();
            c
        })
        .collect();
    let fear_greed = (0..days).map(|_| (rng.unit() * 100.0).floor()).collect();
    Market { days, coins, fear_greed, signals: Default::default() }
}
