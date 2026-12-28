// The crate docs are the README, so its examples are compiled and run by `cargo test`
// as doc tests, and the two can't drift apart.
#![doc = include_str!("../README.md")]

pub mod email;
pub use email::*;

pub mod access;
pub use access::*;

pub mod accounts;
pub use accounts::*;

pub mod http;
pub use http::*;

pub mod error;
pub use error::*;
