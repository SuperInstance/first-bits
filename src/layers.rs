//! Every number in two layers of four bits, the most telling ones first.

/// Codes packed into one byte for two numbers, and what they leave out.
pub(crate) struct Layer {
    pub codes: Vec<u8>,
    pub sides: Vec<Side>,
}

/// What a vector's codes say about it as a whole.
#[derive(Clone, Copy)]
pub(crate) struct Side {
    /// The size of one step. The same in both layers.
    pub unit: f32,
    /// The squared length of the rounded vector, in steps.
    pub square: f32,
    /// How far the rounded vector is from the true one, in steps. Never too
    /// small.
    pub left: f32,
}

/// A code from 0 to 15 stands for one of -15, -13, ... 13, 15 steps.
fn code(steps: f64) -> u8 {
    ((steps + 16.0) / 2.0).floor().clamp(0.0, 15.0) as u8
}

fn steps(code: u8) -> f64 {
    f64::from(code) * 2.0 - 15.0
}

/// Both layers of all vectors, each seen from `middle`.
pub(crate) fn build(data: &[f32], middle: &[f32]) -> [Layer; 2] {
    let dims = middle.len();
    let half = dims.div_ceil(2);
    let count = data.len() / dims;
    let empty = || Layer {
        codes: vec![0; count * half],
        sides: Vec::with_capacity(count),
    };
    let mut layers = [empty(), empty()];
    let mut seen = vec![0f64; dims];
    for (v, vector) in data.chunks_exact(dims).enumerate() {
        for ((s, &x), &m) in seen.iter_mut().zip(vector).zip(middle) {
            *s = f64::from(x) - f64::from(m);
        }
        let most = seen.iter().fold(0f64, |m, s| m.max(s.abs()));
        // The largest number is 16 steps from the middle.
        let unit = if most == 0.0 {
            0.0
        } else {
            ((most / 16.0) as f32).max(f32::MIN_POSITIVE)
        };
        let per = if most == 0.0 {
            0.0
        } else {
            1.0 / f64::from(unit)
        };
        let mut square = [0f64; 2];
        let mut left = [0f64; 2];
        for (d, s) in seen.iter().enumerate() {
            let s = s * per;
            let first = code(s);
            let rough = steps(first);
            let second = code((s - rough) * 16.0);
            let better = rough + steps(second) / 16.0;
            for (l, (code, value)) in [(first, rough), (second, better)].into_iter().enumerate() {
                let shift = if d < half { 0 } else { 4 };
                layers[l].codes[v * half + d % half] |= code << shift;
                square[l] += value * value;
                left[l] += (s - value) * (s - value);
            }
        }
        for l in 0..2 {
            layers[l].sides.push(Side {
                unit,
                square: square[l] as f32,
                left: (left[l].sqrt() * (1.0 + 1e-6)) as f32,
            });
        }
    }
    layers
}
