use crate::kernel::{self, Fine, Rough};
use crate::layers::{self, Layer, Side};
use std::fmt;

/// Vectors, and the first eight bits of all their numbers beside them.
///
/// It borrows the vectors and adds about a quarter of their size.
pub struct Index<'a> {
    data: &'a [f32],
    middle: Vec<f32>,
    layers: [Layer; 2],
    rough: Rough,
    fine: Fine,
}

/// One answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// Which vector, counted from 0.
    pub index: usize,
    /// The squared distance, or the product, in 64 bits.
    pub value: f64,
}

/// How much had to be read for one answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// Vectors of which the first four bits of each number were read: all.
    pub four_bits: usize,
    /// Vectors of which the next four were read as well.
    pub eight_bits: usize,
    /// Vectors that were read in full.
    pub in_full: usize,
}

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The number of dimensions is 0 or above 65,536, or it does not divide the
    /// length of the data, or a query has another length.
    Shape,
    /// The data or the query holds an infinity or something that is not a number.
    NotFinite,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Shape => "1 to 65,536 dimensions, and all lengths must be a multiple of them",
            Error::NotFinite => "the data or the query holds an infinity or a not-a-number",
        })
    }
}

impl std::error::Error for Error {}

/// The most steps of a query to either side, for the first look and for the
/// second. With 15 for a code and 65,536 dimensions the sums stay within 32 bits.
const ROUGH_STEPS: f64 = 127.0;
const FINE_STEPS: f64 = 2047.0;

/// Room for rounding in the bounds, as a share of the squared lengths. The bounds
/// are worked out in 64 bits from values stored in 32, so 1e-7 would do.
const ROOM: f64 = 1e-6;

#[derive(Clone, Copy)]
enum Goal {
    Near,
    Large,
}

/// A point in the midst of the vectors: for each dimension the middle value of up
/// to 255 of them, spread over the data. Any point would give right answers. One
/// in the midst gives them fastest. Not the average, because a single huge number
/// would drag that far away from everything else.
fn middle(data: &[f32], dims: usize) -> Vec<f32> {
    let count = data.len() / dims;
    let taken = count.min(255);
    if taken == 0 {
        return vec![0.0; dims];
    }
    let mut column = vec![0f32; taken];
    (0..dims)
        .map(|d| {
            for (i, c) in column.iter_mut().enumerate() {
                *c = data[i * count / taken * dims + d];
            }
            *column.select_nth_unstable_by(taken / 2, f32::total_cmp).1
        })
        .collect()
}

/// The query in whole steps, and what that leaves out.
struct Asked<S> {
    goal: Goal,
    /// Two halves of the same length, as the codes have them.
    lower: Vec<S>,
    upper: Vec<S>,
    /// 15 times the sum of the steps, because a code c stands for 2c - 15.
    lean: i64,
    unit: f64,
    /// Length of the rounded query, and that squared.
    length: f64,
    square: f64,
    /// Distance of the rounded query from the true one.
    left: f64,
    /// The product of the query and the middle.
    base: f64,
}

/// A vector still in the running. Smaller is better: distances, or products with
/// the sign turned.
struct Candidate {
    index: usize,
    /// It cannot be better than this.
    at_best: f64,
}

impl<S: Copy + Default> Asked<S> {
    /// The least and the most that the value can be.
    fn range(&self, side: &Side, product: f64) -> (f64, f64) {
        let unit = f64::from(side.unit);
        let product = product * self.unit * unit;
        let square = f64::from(side.square) * unit * unit;
        let left = f64::from(side.left) * unit;
        match self.goal {
            Goal::Near => {
                let room = ROOM * (self.square + square);
                let apart = self.square + square - 2.0 * product;
                let left = self.left + left;
                let least = ((apart - room).max(0.0).sqrt() - left).max(0.0);
                let most = (apart + room).max(0.0).sqrt() + left;
                let (least, most) = (least * least, most * most);
                (least * (1.0 - ROOM), most * (1.0 + ROOM))
            }
            Goal::Large => {
                let whole = square.sqrt() + left;
                let off = self.length * left + self.left * whole;
                let off = off + ROOM * (self.length * whole + self.base.abs());
                let value = -(self.base + product);
                (value - off, value + off)
            }
        }
    }

    /// Cheaper than [`range`](Asked::range), and never says so wrongly: is this
    /// vector sure to be worse than `limit`?
    #[inline]
    fn is_worse(&self, side: &Side, product: f64, limit: &Limit) -> bool {
        match self.goal {
            // The same sums as in `range`, with the root on the other side.
            Goal::Near => {
                let unit = f64::from(side.unit);
                let square = self.square + f64::from(side.square) * unit * unit;
                let reach = limit.root + self.left + f64::from(side.left) * unit;
                (1.0 - ROOM) * square - 2.0 * product * self.unit * unit > reach * reach
            }
            Goal::Large => self.range(side, product).0 > limit.value,
        }
    }
}

/// The true value, always added up in the same order.
fn exactly(goal: Goal, query: &[f32], vector: &[f32]) -> f64 {
    let pairs = query
        .iter()
        .zip(vector)
        .map(|(&q, &x)| (f64::from(q), f64::from(x)));
    match goal {
        Goal::Near => pairs.map(|(q, x)| (q - x) * (q - x)).sum(),
        Goal::Large => -pairs.map(|(q, x)| q * x).sum::<f64>(),
    }
}

/// The k-th best so far. `root` is a little more than its square root.
struct Limit {
    value: f64,
    root: f64,
}

impl Limit {
    fn new(value: f64) -> Self {
        // For products the value can be below zero, and the root is not used.
        let root = value.max(0.0).sqrt() * (1.0 + 1e-12);
        Limit { value, root }
    }
}

/// The k smallest values so far, smallest first.
struct Smallest {
    k: usize,
    values: Vec<(f64, usize)>,
}

impl Smallest {
    fn new(k: usize) -> Self {
        Smallest {
            k,
            values: Vec::with_capacity(k + 1),
        }
    }

    /// Whatever is above this is not among the k.
    fn limit(&self) -> Limit {
        Limit::new(if self.values.len() < self.k {
            f64::INFINITY
        } else {
            self.values[self.k - 1].0
        })
    }

    fn offer(&mut self, value: f64, index: usize) {
        if self.values.len() == self.k && value > self.values[self.k - 1].0 {
            return;
        }
        let at = self
            .values
            .partition_point(|&(v, i)| (v, i) < (value, index));
        self.values.insert(at, (value, index));
        self.values.truncate(self.k);
    }
}

impl<'a> Index<'a> {
    /// `data` holds the vectors one after the other, `dims` numbers each.
    pub fn new(data: &'a [f32], dims: usize) -> Result<Self, Error> {
        if dims == 0 || dims > 65_536 || data.len() % dims != 0 {
            return Err(Error::Shape);
        }
        if !data.iter().all(|x| x.is_finite()) {
            return Err(Error::NotFinite);
        }
        let middle = middle(data, dims);
        let (rough, fine) = kernel::best();
        Ok(Index {
            data,
            layers: layers::build(data, &middle),
            middle,
            rough,
            fine,
        })
    }

    /// How many vectors there are.
    pub fn len(&self) -> usize {
        self.layers[0].sides.len()
    }

    /// Are there none?
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The `k` vectors nearest to `query`, the nearest first, with their squared
    /// distances. Of equals, the one that comes first in the data.
    pub fn nearest(&self, query: &[f32], k: usize) -> Result<Vec<Found>, Error> {
        self.nearest_counted(query, k).map(|(found, _)| found)
    }

    /// The `k` vectors with the largest product with `query`, the largest first.
    /// For vectors of length 1 this is the cosine.
    pub fn largest_product(&self, query: &[f32], k: usize) -> Result<Vec<Found>, Error> {
        self.largest_product_counted(query, k)
            .map(|(found, _)| found)
    }

    /// [`nearest`](Index::nearest), and how much was read for it.
    pub fn nearest_counted(&self, query: &[f32], k: usize) -> Result<(Vec<Found>, Work), Error> {
        self.search(query, k, Goal::Near)
    }

    /// [`largest_product`](Index::largest_product), and how much was read for it.
    pub fn largest_product_counted(
        &self,
        query: &[f32],
        k: usize,
    ) -> Result<(Vec<Found>, Work), Error> {
        let (mut found, work) = self.search(query, k, Goal::Large)?;
        for f in &mut found {
            // Not -f.value: a zero should come out without a sign.
            f.value = 0.0 - f.value;
        }
        Ok((found, work))
    }

    fn ask<S: Copy + Default>(
        &self,
        query: &[f32],
        goal: Goal,
        most_steps: f64,
        whole: fn(f64) -> S,
    ) -> Asked<S> {
        let seen: Vec<f64> = query
            .iter()
            .zip(&self.middle)
            .map(|(&q, &m)| match goal {
                Goal::Near => f64::from(q) - f64::from(m),
                Goal::Large => f64::from(q),
            })
            .collect();
        let most = seen.iter().fold(0f64, |m, s| m.max(s.abs()));
        let unit = most / most_steps;
        let half = seen.len().div_ceil(2);
        // An odd number of dimensions leaves the last upper half without a number.
        let mut steps = vec![S::default(); 2 * half];
        let (mut lean, mut square, mut left) = (0i64, 0f64, 0f64);
        for (step, s) in steps.iter_mut().zip(&seen) {
            let rounded = if unit == 0.0 { 0.0 } else { (s / unit).round() };
            *step = whole(rounded);
            lean += 15 * rounded as i64;
            square += rounded * unit * rounded * unit;
            left += (s - rounded * unit) * (s - rounded * unit);
        }
        let upper = steps.split_off(half);
        Asked {
            goal,
            lower: steps,
            upper,
            lean,
            unit,
            length: square.sqrt(),
            square,
            left: left.sqrt() * (1.0 + ROOM),
            base: query
                .iter()
                .zip(&self.middle)
                .map(|(&q, &m)| f64::from(q) * f64::from(m))
                .sum(),
        }
    }

    fn codes(&self, layer: usize, index: usize) -> &[u8] {
        let half = self.middle.len().div_ceil(2);
        &self.layers[layer].codes[index * half..][..half]
    }

    fn search(&self, query: &[f32], k: usize, goal: Goal) -> Result<(Vec<Found>, Work), Error> {
        let dims = self.middle.len();
        if query.len() != dims {
            return Err(Error::Shape);
        }
        if !query.iter().all(|q| q.is_finite()) {
            return Err(Error::NotFinite);
        }
        let k = k.min(self.len());
        let mut work = Work::default();
        if k == 0 {
            return Ok((vec![], work));
        }

        // Four bits of every number.
        let asked = self.ask(query, goal, ROUGH_STEPS, |s| s as i8);
        let mut limits = Smallest::new(k);
        let mut limit = limits.limit();
        let mut running: Vec<Candidate> = Vec::new();
        let half = dims.div_ceil(2);
        let first = &self.layers[0];
        for (index, (side, codes)) in first
            .sides
            .iter()
            .zip(first.codes.chunks_exact(half))
            .enumerate()
        {
            let sum = (self.rough)(&asked.lower, &asked.upper, codes);
            let product = (2 * i64::from(sum) - asked.lean) as f64;
            if !asked.is_worse(side, product, &limit) {
                let (at_best, at_worst) = asked.range(side, product);
                running.push(Candidate { index, at_best });
                if at_worst < limit.value {
                    limits.offer(at_worst, index);
                    limit = limits.limit();
                }
            }
        }
        work.four_bits = self.len();
        running.retain(|c| c.at_best <= limit.value);

        // The next four, of those that are left, with a finer query.
        let asked = self.ask(query, goal, FINE_STEPS, |s| s as i16);
        let product = |layer, index| {
            let sum = (self.fine)(&asked.lower, &asked.upper, self.codes(layer, index));
            (2 * i64::from(sum) - asked.lean) as f64
        };
        let mut better = Smallest::new(k);
        work.eight_bits = running.len();
        for c in &mut running {
            let product = product(0, c.index) + product(1, c.index) / 16.0;
            let (at_best, at_worst) = asked.range(&self.layers[1].sides[c.index], product);
            c.at_best = at_best;
            better.offer(at_worst, c.index);
        }
        let limit = better.limit().value;
        running.retain(|c| c.at_best <= limit);

        // The few that are left in full, the most promising first.
        let order = |a: &Candidate, b: &Candidate| {
            a.at_best.total_cmp(&b.at_best).then(a.index.cmp(&b.index))
        };
        running.sort_unstable_by(order);
        let mut found = Smallest::new(k);
        for c in &running {
            if c.at_best > found.limit().value {
                break;
            }
            let vector = &self.data[c.index * dims..][..dims];
            found.offer(exactly(goal, query, vector), c.index);
            work.in_full += 1;
        }
        let found = found
            .values
            .into_iter()
            .map(|(value, index)| Found { index, value })
            .collect();
        Ok((found, work))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The heart of it: the true value lies between the bounds. With few
    /// dimensions the bounds are nearly reached, so a bound that forgets
    /// something small is found out.
    #[test]
    fn the_truth_lies_between_the_bounds() {
        let mut s = 5u64;
        let mut roll = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 40) as f32 / (1 << 23) as f32 - 1.0
        };
        let mut nearly = [0; 2];
        for round in 0..3000 {
            let dims = 1 + round % 4;
            let far = if round % 3 == 0 { 50.0 } else { 0.0 };
            let data: Vec<f32> = (0..8 * dims).map(|_| roll() + far).collect();
            let index = Index::new(&data, dims).unwrap();
            let query: Vec<f32> = (0..dims).map(|_| roll() + far).collect();
            for goal in [Goal::Near, Goal::Large] {
                let rough = index.ask(&query, goal, ROUGH_STEPS, |s| s as i8);
                let fine = index.ask(&query, goal, FINE_STEPS, |s| s as i16);
                for v in 0..8 {
                    let truth = exactly(goal, &query, &data[v * dims..][..dims]);
                    let product = |l| {
                        let sum = (index.rough)(&rough.lower, &rough.upper, index.codes(l, v));
                        (2 * i64::from(sum) - rough.lean) as f64
                    };
                    let side = index.layers[0].sides[v];
                    let (least, most) = rough.range(&side, product(0));
                    assert!(least <= truth && truth <= most, "{least} {truth} {most}");
                    for (limit, may) in [(truth, false), (least * (1.0 - 1e-9), true)] {
                        let limit = Limit::new(limit);
                        assert!(may || !rough.is_worse(&side, product(0), &limit));
                    }
                    // The second layer, with the rough and with the fine query.
                    let side = index.layers[1].sides[v];
                    let (least, most) = rough.range(&side, product(0) + product(1) / 16.0);
                    assert!(least <= truth && truth <= most, "{least} {truth} {most}");
                    let width = most - least;
                    nearly[0] += u32::from(truth - least < 0.02 * width);
                    nearly[1] += u32::from(most - truth < 0.02 * width);
                    let product = |l| {
                        let sum = (index.fine)(&fine.lower, &fine.upper, index.codes(l, v));
                        (2 * i64::from(sum) - fine.lean) as f64
                    };
                    let (least, most) = fine.range(&side, product(0) + product(1) / 16.0);
                    assert!(least <= truth && truth <= most, "{least} {truth} {most}");
                }
            }
        }
        assert!(nearly.iter().all(|&n| n > 100), "{nearly:?}");
    }
}
