//! Pins the boundary behaviour of `Env::crypto` as defined by the
//! `ui/crypto_hash_of_constant.rs` fixture. Closes #1207.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is included verbatim and these tests call the very definition the
//! lint is exercised against. The `.stderr` golden files only see its call
//! sites at compile time and would not notice a change in what it returns.

// The fixture carries `fn main`, unused cases and `allow`s naming our lints.
#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/crypto_hash_of_constant.rs");

#[test]
fn crypto_returns_the_empty_crypto_handle() {
    let signature: fn(&Env) -> soroban_sdk::crypto::Crypto = Env::crypto;
    let crypto = signature(&Env);
    assert_eq!(std::mem::size_of_val(&crypto), 0);
}

#[test]
fn crypto_handle_hashes_runtime_input_to_the_zeroed_stub_digest() {
    let input = std::hint::black_box(*b"runtime input");
    let crypto = Env.crypto();
    assert_eq!(crypto.sha256(&input), [0; 32]);
    assert_eq!(crypto.keccak256(&input), [0; 32]);
}
