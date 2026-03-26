//! Small gradient-boosted trees on binned inputs.

use super::{Training, sigmoid};
use crate::rng::Rng;

/// Bin 0 means "missing"; bins 1..=32 hold equal shares of the training values.
pub const BINS: usize = 33;

#[derive(Clone, Debug)]
pub struct Params {
    pub trees: usize,
    pub depth: usize,
    pub rate: f64,
    /// Smallest number of rows a split may leave on either side.
    pub min_rows: f64,
    pub l2: f64,
    /// Percent of calendar days each tree sees. Whole days, because coins move together.
    pub day_percent: u32,
    /// Percent of inputs each tree sees.
    pub input_percent: u32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            trees: 150,
            depth: 4,
            rate: 0.04,
            min_rows: 300.0,
            l2: 20.0,
            day_percent: 70,
            input_percent: 50,
        }
    }
}

pub struct Binner {
    k: usize,
    /// Upper edge of bin `b` for input `j` at `j * BINS + b`.
    edges: Vec<f32>,
}

impl Binner {
    pub fn fit(t: &Training) -> Self {
        let k = t.k;
        let mut edges = vec![0f32; k * BINS];
        let mut values = Vec::with_capacity(t.rows.len());
        for j in 0..k {
            values.clear();
            values.extend(
                t.rows.iter().map(|&r| t.x[r as usize * k + j]).filter(|v| !v.is_nan()),
            );
            values.sort_unstable_by(f32::total_cmp);
            if values.is_empty() {
                continue;
            }
            let top = (values.len() - 1) as f64;
            for b in 1..BINS - 1 {
                edges[j * BINS + b] = values[(b as f64 / (BINS - 1) as f64 * top) as usize];
            }
        }
        Self { k, edges }
    }

    fn bin(&self, j: usize, v: f32) -> u8 {
        if v.is_nan() {
            return 0;
        }
        let edges = &self.edges[j * BINS..(j + 1) * BINS];
        let mut b = 1;
        while b < BINS - 1 && v > edges[b] {
            b += 1;
        }
        b as u8
    }

    pub fn row(&self, x: &[f32]) -> Vec<u8> {
        (0..self.k).map(|j| self.bin(j, x[j])).collect()
    }

    pub fn table(&self, t: &Training) -> Vec<u8> {
        let mut out = Vec::with_capacity(t.rows.len() * self.k);
        for &r in t.rows {
            let x = &t.x[r as usize * self.k..(r as usize + 1) * self.k];
            for j in 0..self.k {
                out.push(self.bin(j, x[j]));
            }
        }
        out
    }
}

struct Tree {
    /// Input and threshold of each split, level by level.
    input: Vec<u16>,
    cut: Vec<u8>,
    leaf: Vec<f64>,
    /// Average output below each node, level by level and ending with the leaves. The steps
    /// between them say how much each split moved a forecast.
    mean: Vec<f64>,
}

impl Tree {
    fn empty(leaves: usize) -> Self {
        Self {
            input: vec![0; leaves - 1],
            cut: vec![255; leaves - 1],
            leaf: vec![0.0; leaves],
            mean: vec![0.0; 2 * leaves - 1],
        }
    }

    /// Fills in the average output of every node from its leaves, weighted by `weight`.
    fn average_up(&mut self, weight: &[f64]) {
        let leaves = self.leaf.len();
        let mut w = vec![0.0; 2 * leaves - 1];
        self.mean[leaves - 1..].copy_from_slice(&self.leaf);
        w[leaves - 1..].copy_from_slice(weight);
        for s in (0..leaves - 1).rev() {
            // In level order, the children of node s sit at 2s+1 and 2s+2.
            let (l, r) = (2 * s + 1, 2 * s + 2);
            w[s] = w[l] + w[r];
            self.mean[s] = if w[s] > 0.0 {
                (self.mean[l] * w[l] + self.mean[r] * w[r]) / w[s]
            } else {
                (self.mean[l] + self.mean[r]) / 2.0
            };
        }
    }

    fn leaf_of(&self, bins: &[u8], depth: usize) -> usize {
        let (mut node, mut offset) = (0usize, 0usize);
        for level in 0..depth {
            let s = offset + node;
            node = 2 * node + (bins[self.input[s] as usize] > self.cut[s]) as usize;
            offset += 1 << level;
        }
        node
    }
}

pub struct Trees {
    depth: usize,
    start: f64,
    trees: Vec<Tree>,
}

impl Trees {
    pub fn fit(bins: &[u8], t: &Training, p: &Params, seed: u32) -> Self {
        let (k, n) = (t.k, t.rows.len());
        let mut rng = Rng::new(seed);
        let share = t.y.iter().map(|&v| v as f64).sum::<f64>() / n as f64;
        let share = share.clamp(1e-6, 1.0 - 1e-6);
        let start = (share / (1.0 - share)).ln();

        let mut z = vec![start; n];
        let mut g = vec![0f32; n];
        let mut h = vec![0f32; n];
        let mut node = vec![0u8; n];
        let mut seen = vec![false; n];
        let leaves = 1usize << p.depth;
        let cells = (leaves / 2) * k * BINS;
        // Gradient sum, curvature sum and row count of a bin sit side by side, which is much
        // faster than three separate tables.
        let mut sums = vec![[0f64; 3]; cells];
        let mut day_in = vec![false; t.days.max(3420)];
        let mut use_input = vec![false; k];
        let mut trees = Vec::with_capacity(p.trees);

        for _ in 0..p.trees {
            for d in day_in.iter_mut() {
                *d = rng.next_u32() % 100 < p.day_percent;
            }
            for i in 0..n {
                let q = sigmoid(z[i]);
                g[i] = (q - t.y[i] as f64) as f32;
                h[i] = (q * (1.0 - q)) as f32;
                node[i] = 0;
                seen[i] = day_in[t.day[i] as usize];
            }
            for u in use_input.iter_mut() {
                *u = rng.next_u32() % 100 < p.input_percent;
            }
            let active: Vec<usize> = (0..k).filter(|&j| use_input[j]).collect();
            let mut tree = Tree::empty(leaves);
            let mut offset = 0;
            for level in 0..p.depth {
                let nodes = 1usize << level;
                sums[..nodes * k * BINS].fill([0.0; 3]);
                for i in 0..n {
                    if !seen[i] {
                        continue;
                    }
                    let row = &bins[i * k..(i + 1) * k];
                    let base = node[i] as usize * k * BINS;
                    let (gi, hi) = (g[i] as f64, h[i] as f64);
                    for &j in &active {
                        let cell = &mut sums[base + j * BINS + row[j] as usize];
                        cell[0] += gi;
                        cell[1] += hi;
                        cell[2] += 1.0;
                    }
                }
                for a in 0..nodes {
                    let mut best = 1e-3;
                    for &j in &active {
                        let at = a * k * BINS + j * BINS;
                        let bins = &sums[at..at + BINS];
                        let (mut tg, mut th, mut tn) = (0.0, 0.0, 0.0);
                        for c in bins {
                            tg += c[0];
                            th += c[1];
                            tn += c[2];
                        }
                        let whole = tg * tg / (th + p.l2);
                        let (mut lg, mut lh, mut ln) = (0.0, 0.0, 0.0);
                        for (b, c) in bins[..BINS - 1].iter().enumerate() {
                            lg += c[0];
                            lh += c[1];
                            ln += c[2];
                            if ln < p.min_rows || tn - ln < p.min_rows {
                                continue;
                            }
                            let (rg, rh) = (tg - lg, th - lh);
                            let gain = lg * lg / (lh + p.l2) + rg * rg / (rh + p.l2) - whole;
                            if gain > best {
                                best = gain;
                                tree.input[offset + a] = j as u16;
                                tree.cut[offset + a] = b as u8;
                            }
                        }
                    }
                }
                for i in 0..n {
                    let a = node[i] as usize;
                    let s = offset + a;
                    let right = bins[i * k + tree.input[s] as usize] > tree.cut[s];
                    node[i] = (2 * a + right as usize) as u8;
                }
                offset += nodes;
            }
            let (mut lg, mut lh) = (vec![0f64; leaves], vec![0f64; leaves]);
            for i in 0..n {
                if seen[i] {
                    lg[node[i] as usize] += g[i] as f64;
                    lh[node[i] as usize] += h[i] as f64;
                }
            }
            for a in 0..leaves {
                tree.leaf[a] = -p.rate * lg[a] / (lh[a] + p.l2);
            }
            for i in 0..n {
                z[i] += tree.leaf[node[i] as usize];
            }
            tree.average_up(&lh);
            trees.push(tree);
        }
        Self { depth: p.depth, start, trees }
    }

    pub fn log_odds(&self, bins: &[u8]) -> f64 {
        self.start + self.trees.iter().map(|t| t.leaf[t.leaf_of(bins, self.depth)]).sum::<f64>()
    }

    /// How much each of the `inputs` pushed this forecast, in log-odds.
    pub fn pushes(&self, bins: &[u8], inputs: usize) -> Vec<f64> {
        let mut out = vec![0.0; inputs];
        for t in &self.trees {
            let mut s = 0usize;
            for _ in 0..self.depth {
                let right = bins[t.input[s] as usize] > t.cut[s];
                let next = 2 * s + 1 + right as usize;
                out[t.input[s] as usize] += t.mean[next] - t.mean[s];
                s = next;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_a_rule_a_straight_line_cannot() {
        // "Yes" only when the two inputs have the same sign.
        let mut rng = Rng::new(11);
        let n = 6000usize;
        let (mut x, mut y, mut day) = (vec![], vec![], vec![]);
        for i in 0..n {
            let (a, b) = (rng.unit() as f32 - 0.5, rng.unit() as f32 - 0.5);
            x.extend([a, b]);
            y.push((a * b > 0.0) as u8);
            day.push((i / 10) as u32);
        }
        let rows: Vec<u32> = (0..n as u32).collect();
        let t = Training { k: 2, x: &x, rows: &rows, y: &y, day: &day, days: n / 10 };
        let binner = Binner::fit(&t);
        let p = Params { input_percent: 100, min_rows: 50.0, rate: 0.2, ..Params::default() };
        let m = Trees::fit(&binner.table(&t), &t, &p, 3);
        let p_same = sigmoid(m.log_odds(&binner.row(&[0.3, 0.3])));
        let p_diff = sigmoid(m.log_odds(&binner.row(&[0.3, -0.3])));
        assert!(p_same > 0.9 && p_diff < 0.1, "{p_same} {p_diff}");

        // The pushes plus the typical forecast must add up to the forecast itself.
        let bins = binner.row(&[0.3, -0.3]);
        let typical = m.start + m.trees.iter().map(|t| t.mean[0]).sum::<f64>();
        let total = typical + m.pushes(&bins, 2).iter().sum::<f64>();
        assert!((total - m.log_odds(&bins)).abs() < 1e-9);
    }

    #[test]
    fn missing_values_get_their_own_bin() {
        let x = [1.0f32, 2.0, f32::NAN, 4.0];
        let rows = [0u32, 1, 2, 3];
        let t = Training { k: 1, x: &x, rows: &rows, y: &[0, 1, 0, 1], day: &rows, days: 4 };
        let b = Binner::fit(&t);
        assert_eq!(b.row(&[f32::NAN]), vec![0]);
        assert!(b.row(&[1.0])[0] < b.row(&[4.0])[0]);
    }
}
