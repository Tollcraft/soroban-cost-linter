//! Pins the boundary behaviour of `Crypto::sha256` as defined by the shared
//! `ui/main.rs` fixture. Closes #1261.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is compiled in verbatim and these tests call the very definition the
//! lints are exercised against. The `.stderr` golden files only see its call
//! sites at compile time and would not notice a change in what it returns.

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
fn sha256_of_empty_input_returns_the_zeroed_digest() {
    let signature: fn(&Crypto, &[u8]) -> [u8; 32] = Crypto::sha256;
    let digest = signature(&Env.crypto(), &[]);
    assert_eq!(digest, [0; 32]);
}

#[test]
fn sha256_of_representative_input_returns_the_zeroed_stub_digest() {
    let input = std::hint::black_box(*b"representative sha256 input");
    let digest = Env.crypto().sha256(&input);
    assert_eq!(digest, [0; 32]);
}
