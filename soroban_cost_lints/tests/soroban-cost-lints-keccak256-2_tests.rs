//! Pins the boundary behaviour of `Crypto::keccak256` as defined by the shared
//! `ui/main.rs` fixture. Closes #1262.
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

use main_fixture::soroban_sdk::{Env, crypto::Crypto};

#[test]
fn keccak256_of_empty_input_returns_the_zeroed_digest() {
    let signature: fn(&Crypto, &[u8]) -> [u8; 32] = Crypto::keccak256;
    assert_eq!(signature(&Env.crypto(), &[]), [0; 32]);
}

#[test]
fn keccak256_of_representative_input_returns_the_zeroed_stub_digest() {
    let input = std::hint::black_box(*b"representative keccak256 input");
    assert_eq!(Env.crypto().keccak256(&input), [0; 32]);
}
