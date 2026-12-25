//! The exact nearest vectors, by reading the first four bits of every number and
//! the rest of almost none.
//!
//! ```
//! use first_bits::Index;
//!
//! // Three points in the plane, one after the other.
//! let points = [0.0, 0.0, 3.0, 4.0, 1.0, 1.0f32];
//! let index = Index::new(&points, 2).unwrap();
//!
//! let near = index.nearest(&[1.0, 2.0], 2).unwrap();
//! assert_eq!((near[0].index, near[0].value), (2, 1.0)); // squared distance 1
//! assert_eq!((near[1].index, near[1].value), (0, 5.0));
//! ```
//!
//! The answer is the one that comparing with every vector in full would give:
//! the same vectors, in the same order, with the same values to the last bit,
//! on every machine. Nothing is estimated. What is left out is left out because
//! it cannot matter.
#![deny(unsafe_code)]
#![warn(missing_docs)]

mod index;
mod kernel;
mod layers;

pub use index::{Error, Found, Index, Work};
