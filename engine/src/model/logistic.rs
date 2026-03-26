//! Logistic regression with ridge, fitted by Newton's method.

use super::{Training, sigmoid};

pub struct Logistic {
    pub mean: Vec<f64>,
    pub sd: Vec<f64>,
    /// One weight per input, then the bias.
    pub w: Vec<f64>,
}

/// Solves A·x = b in place by Gauss-Jordan. `a` is row-major with the right-hand side last.
pub fn solve(a: &mut [f64], n: usize) {
    let width = n + 1;
    for p in 0..n {
        let pivot = a[p * width + p];
        for c in p..width {
            a[p * width + c] /= pivot;
        }
        for r in 0..n {
            if r == p {
                continue;
            }
            let m = a[r * width + p];
            if m != 0.0 {
                for c in p..width {
                    a[r * width + c] -= m * a[p * width + c];
                }
            }
        }
    }
}

impl Logistic {
    pub fn fit(t: &Training) -> Self {
        let k = t.k;
        let n = t.rows.len();
        let (mut mean, mut sd) = (vec![0.0; k], vec![1.0; k]);
        for j in 0..k {
            let (mut m, mut s, mut s2) = (0u32, 0.0f64, 0.0f64);
            for &r in t.rows {
                let v = t.x[r as usize * k + j];
                if !v.is_nan() {
                    m += 1;
                    s += v as f64;
                    s2 += (v * v) as f64;
                }
            }
            if m > 0 {
                mean[j] = s / m as f64;
                sd[j] = (s2 / m as f64 - mean[j] * mean[j]).max(0.0).sqrt() + 1e-9;
            }
        }
        let mut x = vec![0f32; n * k];
        for (i, &r) in t.rows.iter().enumerate() {
            for j in 0..k {
                let v = t.x[r as usize * k + j];
                if !v.is_nan() {
                    x[i * k + j] = ((v as f64 - mean[j]) / sd[j]) as f32;
                }
            }
        }

        let ridge = 0.01 * n as f64;
        let width = k + 2;
        let mut w = vec![0.0; k + 1];
        let mut a = vec![0.0; (k + 1) * width];
        for _ in 0..8 {
            a.fill(0.0);
            for i in 0..n {
                let row = &x[i * k..(i + 1) * k];
                let mut z = w[k];
                for j in 0..k {
                    z += w[j] * row[j] as f64;
                }
                let p = sigmoid(z);
                let g = t.y[i] as f64 - p;
                let q = p * (1.0 - p);
                for r in 0..=k {
                    let xr = if r < k { row[r] as f64 } else { 1.0 };
                    let line = &mut a[r * width..(r + 1) * width];
                    line[k + 1] += g * xr;
                    let qx = q * xr;
                    for c in r..k {
                        line[c] += qx * row[c] as f64;
                    }
                    line[k] += qx;
                }
            }
            for r in 0..k {
                a[r * width + r] += ridge;
                a[r * width + k + 1] -= ridge * w[r];
            }
            a[k * width + k] += 1e-6;
            for r in 0..=k {
                for c in 0..r {
                    a[r * width + c] = a[c * width + r];
                }
            }
            solve(&mut a, k + 1);
            let mut change = 0.0;
            for r in 0..=k {
                let step = a[r * width + k + 1];
                w[r] += step;
                change += step.abs();
            }
            if change < 1e-6 {
                break;
            }
        }
        Self { mean, sd, w }
    }

    pub fn log_odds(&self, x: &[f32]) -> f64 {
        let k = self.mean.len();
        let mut z = self.w[k];
        for j in 0..k {
            if !x[j].is_nan() {
                z += self.w[j] * (x[j] as f64 - self.mean[j]) / self.sd[j];
            }
        }
        z
    }

    /// How much each input pushed this forecast, in log-odds.
    pub fn pushes(&self, x: &[f32]) -> Vec<f64> {
        (0..self.mean.len())
            .map(|j| {
                if x[j].is_nan() {
                    0.0
                } else {
                    self.w[j] * (x[j] as f64 - self.mean[j]) / self.sd[j]
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn solves_a_small_system() {
        // 2x + y = 5, x + 3y = 10  ->  x = 1, y = 3
        let mut a = vec![2.0, 1.0, 5.0, 1.0, 3.0, 10.0];
        solve(&mut a, 2);
        assert!((a[2] - 1.0).abs() < 1e-12 && (a[5] - 3.0).abs() < 1e-12);
    }

    #[test]
    fn learns_which_input_matters() {
        let mut rng = Rng::new(5);
        let n = 4000;
        let (mut x, mut y) = (vec![], vec![]);
        for _ in 0..n {
            let (a, b) = (rng.unit() as f32 - 0.5, rng.unit() as f32 - 0.5);
            x.extend([a, b]);
            y.push((rng.unit() < sigmoid(3.0 * a as f64)) as u8);
        }
        let rows: Vec<u32> = (0..n as u32).collect();
        let t = Training { k: 2, x: &x, rows: &rows, y: &y, day: &rows, days: n };
        let m = Logistic::fit(&t);
        assert!(m.w[0] > 5.0 * m.w[1].abs(), "weights {:?}", m.w);
        assert!(m.log_odds(&[0.5, 0.0]) > 0.5 && m.log_odds(&[-0.5, 0.0]) < -0.5);
    }
}
