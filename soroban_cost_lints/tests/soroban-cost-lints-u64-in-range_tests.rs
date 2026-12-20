//! Pins the boundary behaviour of `Prng::u64_in_range` as defined by the shared
//! `ui/main.rs` fixture. Closes #1264.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is mounted verbatim and these tests call the very definition the
//! lints are exercised against.

// The fixture carries `fn main`, unused cases and parameters, and `allow`s
// naming our lints.
#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

// `ui/main.rs` opens with inner attributes, which `include!` rejects, so it is
// mounted as a module instead.
#[rustfmt::skip]
#[path = "../ui/main.rs"]
mod main_fixture;

use main_fixture::soroban_sdk::{Env, prng::Prng};

#[test]
fn u64_in_range_of_an_empty_zero_range_returns_zero() {
    let signature: fn(&Prng, u64, u64) -> u64 = Prng::u64_in_range;
    assert_eq!(signature(&Env.prng(), 0, 0), 0);
}

#[test]
fn u64_in_range_of_a_representative_range_returns_the_stub_zero() {
    let (low, high) = std::hint::black_box((5, 100));
    assert_eq!(Env.prng().u64_in_range(low, high), 0);
}
