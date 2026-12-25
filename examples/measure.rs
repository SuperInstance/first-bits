//! `cargo run --release --example measure -- file.bin`
//!
//! The file: three whole numbers of 32 bits (vectors, dimensions, queries), then
//! the vectors and the queries as 32-bit floats. Without a file, random vectors.
use first_bits::{Found, Index, Work};
use std::time::Instant;

fn read(path: &str) -> (Vec<f32>, usize, Vec<f32>) {
    let bytes = std::fs::read(path).expect("cannot read the file");
    let word = |i: usize| <[u8; 4]>::try_from(&bytes[4 * i..4 * i + 4]).unwrap();
    let [n, dims, _] = [0, 1, 2].map(|i| u32::from_le_bytes(word(i)) as usize);
    let mut data: Vec<f32> = (3..bytes.len() / 4)
        .map(|i| f32::from_le_bytes(word(i)))
        .collect();
    let queries = data.split_off(n * dims);
    (data, dims, queries)
}

fn random() -> (Vec<f32>, usize, Vec<f32>) {
    let mut s = 1u64;
    let mut roll = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 40) as f32 / (1 << 24) as f32
    };
    let mut bell = || (0..6).map(|_| roll()).sum::<f32>() - 3.0;
    let data = (0..100_000 * 128).map(|_| bell()).collect();
    (data, 128, (0..100 * 128).map(|_| bell()).collect())
}

/// Every vector in full, 16 numbers at a time.
fn in_full(data: &[f32], query: &[f32], k: usize) -> Vec<Found> {
    let mut all: Vec<Found> = data
        .chunks_exact(query.len())
        .enumerate()
        .map(|(index, x)| {
            let mut sums = [0f32; 16];
            for (x, q) in x.chunks(16).zip(query.chunks(16)) {
                for ((s, x), q) in sums.iter_mut().zip(x).zip(q) {
                    *s += (x - q) * (x - q);
                }
            }
            Found {
                index,
                value: sums.iter().sum::<f32>().into(),
            }
        })
        .collect();
    let order = |a: &Found, b: &Found| a.value.total_cmp(&b.value).then(a.index.cmp(&b.index));
    all.select_nth_unstable_by(k - 1, order);
    all.truncate(k);
    all.sort_by(order);
    all
}

fn main() {
    let (data, dims, queries) = std::env::args().nth(1).map_or_else(random, |p| read(&p));
    let t = Instant::now();
    let index = Index::new(&data, dims).unwrap();
    println!(
        "{} vectors of {dims} numbers, index made in {:.1} s",
        index.len(),
        t.elapsed().as_secs_f64()
    );
    let queries: Vec<&[f32]> = queries.chunks(dims).collect();
    let n = queries.len() as f64;
    for k in [1, 10, 100] {
        for near in [true, false] {
            let mut sum = Work::default();
            let t = Instant::now();
            for q in &queries {
                let (_, w) = if near {
                    index.nearest_counted(q, k)
                } else {
                    index.largest_product_counted(q, k)
                }
                .unwrap();
                sum.eight_bits += w.eight_bits;
                sum.in_full += w.in_full;
            }
            let ms = t.elapsed().as_secs_f64() * 1e3 / n;
            let share = |x: usize| x as f64 / n / index.len() as f64;
            println!(
                "k {k:>3} {}: {ms:>7.2} ms a query; read on with {:>7.3}%, in full {:>6.0} vectors; {:.2} bits of every number",
                if near { "nearest" } else { "product" },
                100.0 * share(sum.eight_bits),
                sum.in_full as f64 / n,
                4.0 + 4.0 * share(sum.eight_bits) + 32.0 * share(sum.in_full)
            );
        }
    }
    let t = Instant::now();
    let few = &queries[..queries.len().min(20)];
    let mut same = 0;
    for q in few {
        let ids = |f: Vec<Found>| f.into_iter().map(|f| f.index).collect::<Vec<_>>();
        same += usize::from(ids(in_full(&data, q, 10)) == ids(index.nearest(q, 10).unwrap()));
    }
    println!(
        "every vector in full, 32-bit sums: about {:.1} ms a query; same ten for {same} of {}",
        t.elapsed().as_secs_f64() * 1e3 / few.len() as f64,
        few.len()
    );
}
