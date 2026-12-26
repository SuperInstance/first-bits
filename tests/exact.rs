//! Every answer is compared with looking at every vector in full.
use first_bits::{Error, Found, Index};

struct Dice(u64);
impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 11
    }
    fn unit(&mut self) -> f32 {
        (self.roll() as f64 / (1u64 << 53) as f64) as f32
    }
    /// Roughly a bell curve around 0.
    fn bell(&mut self) -> f32 {
        (0..6).map(|_| self.unit()).sum::<f32>() - 3.0
    }
}

fn in_full(data: &[f32], query: &[f32], k: usize, near: bool) -> Vec<Found> {
    let mut all: Vec<Found> = data
        .chunks(query.len())
        .enumerate()
        .map(|(index, x)| {
            let pairs = query
                .iter()
                .zip(x)
                .map(|(&q, &x)| (f64::from(q), f64::from(x)));
            let value = if near {
                pairs.map(|(q, x)| (q - x) * (q - x)).sum()
            } else {
                0.0 - -pairs.map(|(q, x)| q * x).sum::<f64>()
            };
            Found { index, value }
        })
        .collect();
    all.sort_by(|a, b| {
        let (a, b) = if near { (a, b) } else { (b, a) };
        a.value.partial_cmp(&b.value).unwrap()
    });
    if !near {
        // Of equals, the first in the data.
        all.sort_by(|a, b| {
            b.value
                .partial_cmp(&a.value)
                .unwrap()
                .then(a.index.cmp(&b.index))
        });
    }
    all.truncate(k);
    all
}

fn check(data: &[f32], dims: usize, queries: &[Vec<f32>]) {
    let index = Index::new(data, dims).unwrap();
    for q in queries {
        for k in [0, 1, 3, 10, usize::MAX] {
            assert_eq!(
                index.nearest(q, k).unwrap(),
                in_full(data, q, k, true),
                "k {k}, {dims} dims"
            );
            assert_eq!(
                index.largest_product(q, k).unwrap(),
                in_full(data, q, k, false),
                "k {k}, {dims} dims"
            );
        }
    }
}

#[test]
fn random_vectors_of_every_small_size() {
    let mut dice = Dice(1);
    for dims in (1..20).chain([31, 64, 129]) {
        for count in [0, 1, 2, 17, 300] {
            let data: Vec<f32> = (0..dims * count).map(|_| dice.bell()).collect();
            let mut queries: Vec<Vec<f32>> = (0..4)
                .map(|_| (0..dims).map(|_| dice.bell()).collect())
                .collect();
            queries.push(vec![0.0; dims]);
            if count > 0 {
                queries.push(data[..dims].to_vec()); // one that is there
            }
            check(&data, dims, &queries);
        }
    }
}

/// Where rounding could go wrong: huge, tiny, far from zero, all the same,
/// mostly zero, one number that dwarfs the rest, many equals.
#[test]
fn awkward_vectors() {
    let mut dice = Dice(2);
    let kinds: [&dyn Fn(&mut Dice) -> f32; 10] = [
        &|d| d.bell() * 1e37,
        &|d| d.bell() * 1e-38,
        &|d| d.bell() * 1e-44,
        &|d| 1e7 + d.bell(),
        &|d| 1e30 + d.bell(),
        &|_| 0.1,
        &|_| 0.0,
        &|d| if d.roll() % 20 == 0 { d.bell() } else { 0.0 },
        &|d| if d.roll() % 50 == 0 { 1e20 } else { d.bell() },
        &|d| (d.roll() % 3) as f32 - 1.0,
    ];
    for (i, kind) in kinds.iter().enumerate() {
        for dims in [1, 2, 7, 40] {
            let data: Vec<f32> = (0..dims * 200).map(|_| kind(&mut dice)).collect();
            let mut queries: Vec<Vec<f32>> = (0..3)
                .map(|_| (0..dims).map(|_| kind(&mut dice)).collect())
                .collect();
            queries.push(data[dims * 5..dims * 6].to_vec());
            queries.push((0..dims).map(|_| kinds[(i + 1) % 10](&mut dice)).collect());
            check(&data, dims, &queries);
        }
    }
    let ends: Vec<f32> = (0..600)
        .map(|i| if i % 7 < 3 { f32::MAX } else { f32::MIN })
        .collect();
    check(
        &ends,
        6,
        &[vec![f32::MAX; 6], vec![f32::MIN; 6], vec![0.0; 6]],
    );
}

/// Clusters, as real vectors have: near ones are much nearer than the rest.
#[test]
fn clusters_and_little_work() {
    let mut dice = Dice(3);
    let dims = 96;
    let hearts: Vec<f32> = (0..dims * 50).map(|_| dice.bell()).collect();
    let data: Vec<f32> = (0..5000)
        .flat_map(|v| {
            let heart = hearts[(v % 50) * dims..][..dims].to_vec();
            heart
                .into_iter()
                .map(|h| h + dice.bell() * 0.3)
                .collect::<Vec<_>>()
        })
        .collect();
    let queries: Vec<Vec<f32>> = (0..10)
        .map(|q| data[q * dims..][..dims].iter().map(|x| x + 0.01).collect())
        .collect();
    check(&data, dims, &queries);
    let (_, work) = Index::new(&data, dims)
        .unwrap()
        .nearest_counted(&queries[0], 10)
        .unwrap();
    assert_eq!(work.four_bits, 5000);
    assert!(work.eight_bits < 500 && work.in_full < 50, "{work:?}");
}

#[test]
fn what_is_refused() {
    let shape = |data: &[f32], dims| Index::new(data, dims).err();
    assert_eq!(shape(&[1.0; 5], 2), Some(Error::Shape));
    assert_eq!(shape(&[1.0; 5], 0), Some(Error::Shape));
    assert_eq!(shape(&[], 65_537), Some(Error::Shape));
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(shape(&[1.0, bad], 2), Some(Error::NotFinite));
        let data = [1.0, 2.0];
        let index = Index::new(&data, 2).unwrap();
        assert_eq!(index.nearest(&[bad, 0.0], 1), Err(Error::NotFinite));
        assert_eq!(index.nearest(&[0.0], 1), Err(Error::Shape));
    }
}

/// One absurd number must not slow down the search for all the others. A tester
/// found that it did: it had dragged the middle away.
#[test]
fn one_outlier_does_little_harm() {
    let mut dice = Dice(4);
    let dims = 32;
    let mut data: Vec<f32> = (0..dims * 4000).map(|_| dice.bell()).collect();
    data[dims * 1234 + 5] = 1e30;
    let query: Vec<f32> = (0..dims).map(|_| dice.bell()).collect();
    check(&data, dims, std::slice::from_ref(&query));
    let (_, work) = Index::new(&data, dims)
        .unwrap()
        .nearest_counted(&query, 10)
        .unwrap();
    assert!(work.in_full < 200, "{work:?}");
}
