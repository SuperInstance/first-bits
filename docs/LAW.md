# How many bits does a question need?

Someone asks for the ten nearest of half a million vectors. Every number is stored in 32 bits. How many of them have to be read before the answer is certain?

**About two of the 32, and you can work it out beforehand.**

## The forecast

A vector lies at distance *d*. The tenth nearest lies at *d_k*. The vector can be put aside as soon as its rounded self is off by less than the gap, *d − d_k*.

Rounding *D* numbers from the range −*m* to *m* to *b* bits is off by about 2*m*/2ᵇ × √(*D*/12). So it takes

    b = log2( 2 m sqrt(D / 12) / (d - d_k) )

bits of each number. In words: **halve the gap, and it costs one bit more.** The number of dimensions does not matter by itself. It matters because random vectors in many dimensions are all about equally far away, so the gap closes.

## The count

`docs/law.py` rounds real and random vectors one bit at a time and notes when each drops out.

| Vectors | Dimensions | *d_k*/*d*, middle value | Bits counted | Bits forecast | Forecast within one bit |
|---|---|---|---|---|---|
| Random, bell curve | 4 | 0.19 | 1.15 | 1.06 | 99.5% |
| | 16 | 0.54 | 1.50 | 1.48 | 99.9% |
| | 64 | 0.77 | 2.67 | 2.76 | 99.9% |
| | 256 | 0.88 | 3.94 | 4.00 | 100% |
| | 1,024 | 0.94 | 5.15 | 5.19 | 100% |
| Random, even | 1,024 | 0.95 | 4.34 | 4.32 | 100% |
| Words (GloVe) | 300 | 0.60 | 1.79 | 2.17 | 99.2% |
| Words, all of length 1 | 300 | 0.59 | 1.72 | 2.28 | 99.3% |
| Handwritten digits | 64 | 0.44 | 1.38 | 1.40 | 100% |

Four times the dimensions cost random vectors about one bit more. Words need two bits, though they have 300 dimensions. Real vectors lie in groups, and that keeps the gap open.

The forecast is a little high for words. It takes the numbers to be spread evenly over the range, and word vectors have a few large numbers and many small ones.

10,000 vectors for the random rows, 20,000 or all for the others, 8 questions each, *k* = 10.

## What we expected and did not find

**We expected to have to turn the vectors first.** Published methods rotate the space so that the first few numbers carry the most, and then read those. We tried it on 19,900 word vectors, asking for ten:

| | Bits read of every number |
|---|---|
| Rotated, whole 32-bit numbers, the most telling first | 4.15 |
| Rotated, one bit of every number at a time | 2.46 |
| **Not rotated, one bit of every number at a time** | **2.15** |

For 64 random numbers it was 18.9 bits against 3.4. A little of everything beat all of a little, and the turning did not pay. So the library does not turn anything. (These counts take the tenth distance as known from the start. The library has to find it.)

**We expected one bit at a time to be best.** It reads the least, but processors like to do the same to all. Four bits at once is a little more to read and a good deal simpler to do.
