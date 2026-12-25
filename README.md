# first-bits

[![CI](https://github.com/SuperInstance/first-bits/actions/workflows/ci.yml/badge.svg)](https://github.com/SuperInstance/first-bits/actions/workflows/ci.yml) [![License](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

**The exact nearest vectors, by reading the first four bits of every number and the rest of almost none.**

You look for a friend in a crowd. You do not study each face. You glance at everyone, and nearly all of them are plainly not your friend. Then you look properly at the few who might be.

This library does that with vectors, and it can prove that the ones it passed over were strangers.

```rust
use first_bits::Index;

// Three points in the plane, one after the other.
let points = [0.0, 0.0, 3.0, 4.0, 1.0, 1.0f32];
let index = Index::new(&points, 2).unwrap();

let near = index.nearest(&[1.0, 2.0], 2).unwrap();
assert_eq!((near[0].index, near[0].value), (2, 1.0)); // squared distance 1
```

```toml
[dependencies]
first-bits = { git = "https://github.com/SuperInstance/first-bits" }
```

- **Exact.** The same vectors, in the same order, with the same values to the last bit, as comparing with each one in full.
- **Nothing to tune and nothing to train.** One pass over the data, about seven millionths of a second per vector of 300 numbers.
- **Small.** It borrows your vectors and adds about a quarter of their size. No dependencies.
- **Up to 65,536 dimensions.** Infinities and not-a-numbers are refused, with an error.
- **Two questions:** `nearest`, and `largest_product` (the cosine, for vectors of length 1).

## Measured

513,957 word vectors of 300 numbers, 200 questions, one core of a shared cloud machine (Intel Xeon, 2.1 GHz):

| | Nearest one | Nearest ten | Bits read of every number |
|---|---|---|---|
| **first-bits** | **19 ms** | **21 ms** | 4.1 |
| FAISS 1.16 `IndexFlatL2` | 60 ms | 59 ms | 32 |

Of the 513,957 vectors, 13 were read in full to find the ten.

**Where it does not win.** 100,000 *random* vectors of 128 numbers:

| | Nearest one | Nearest ten |
|---|---|---|
| first-bits | **1.5 ms** | 2.3 ms |
| FAISS 1.16 `IndexFlatL2` | 2.0 ms | **1.9 ms** |

Random vectors are all about equally far away, so more of them need a second look. The data is also small enough to stay close to the processor, so reading less helps less.

Try your own: `cargo run --release --example measure -- file.bin`. The start of `examples/measure.rs` describes the file, and `docs/words.py` makes the one above.

## How it works

1. **At the start**, every number is rounded to four bits, and what is left over to another four. For each vector we note how far the rounded one is from the true one.
2. **A question** first goes past the four-bit copies of all vectors. The rounded distance, give or take what was noted, gives a least and a most. If the least is above the most of ten others, the vector is out.
3. **The few that are left** are looked at with eight bits, and the last handful in full, the most promising first.

Everything that rounding could spoil is in the bounds, including the rounding of the bounds.

## How many bits does a question need?

You can work it out: halve the gap between the vectors you want and the others, and it costs one bit more. For word vectors two bits would do. [docs/LAW.md](docs/LAW.md) has the forecast, the count that checks it, and two things that we expected and did not find.

## When to use something else

- **Vectors that are mostly zeros,** such as word counts. A plain list of who has which word is far faster: in a newcomer's test on 20,000 short texts, up to 20 times.
- **Many millions of vectors.** This still passes every one. An index that skips most of them (HNSW, IVF) is far faster and now and then misses one.
- **Data that changes all the time.** The index is made in one go.
- **Several cores.** One question uses one. Asking different questions from several threads is fine.

## Is this new?

The parts are not. Looking at rounded vectors first and proving the rest away goes back to the VA-file (Weber, Schek and Blott, 1998), and stopping at the right moment to Seidl and Kriegel (1998). Reading by bits with a bound is in ANSMET and BitNN, which are made for special hardware. Panorama and PDX read a few whole numbers first. RaBitQ reads bits with a bound that holds with high probability.

What we have not seen elsewhere is the short rule for how many bits are needed, checked by counting, and the finding that no rotation is needed. If you know of an earlier source, please open an issue.

## How it is checked

- Every answer is compared with the full search: 1 to 129 dimensions, huge and tiny numbers, numbers far from zero, all equal, mostly zero, the largest that fit.
- The bounds are tested by themselves, with few dimensions, where the truth comes close to them.
- We planted eight mistakes, such as forgetting one rounding or a bound that is 5% too narrow. The tests caught all eight. (An earlier version of the tests missed two of the first six. That is why the bounds now have a test of their own.)
- A newcomer built a small tool with it and tried to break it. The answers held. One absurdly large number in the data made every search 13 to 20 times slower. That is repaired, and tested.

There is `unsafe` code in one place: the loops for processors with AVX2. On other machines a plain loop gives the same whole numbers.

## Family

[tack-and-tell](https://github.com/SuperInstance/tack-and-tell) (how far, from direction alone), [fair-shake](https://github.com/SuperInstance/fair-shake) (a coin before each push), [qthe](https://github.com/SuperInstance/qthe) (votes that know when they are settled). They share one thought: keep what you do not know next to what you know, and stop when it no longer matters.

## License

MIT
