//! Pins the boundary behaviour of `Env::crypto` as defined by the shared
//! `ui/main.rs` fixture. Closes #1250.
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
fn crypto_with_no_arguments_returns_the_empty_crypto_handle() {
    let signature: fn(&Env) -> Crypto = Env::crypto;
    let crypto = signature(&Env);
    assert_eq!(std::mem::size_of_val(&crypto), 0);
    assert_eq!(crypto.sha256(&[]), [0; 32]);
    assert_eq!(crypto.keccak256(&[]), [0; 32]);
    crypto.ed25519_verify(&[], &[], &[]);
}

#[test]
fn crypto_from_a_cloned_env_hashes_representative_input_to_zeroed_digests() {
    let env = Env.clone();
    let input = std::hint::black_box(*b"representative crypto input");
    let crypto: Crypto = env.crypto();
    assert_eq!(crypto.sha256(&input), [0; 32]);
    assert_eq!(crypto.keccak256(&input), [0; 32]);
}
