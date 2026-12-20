//! Pins the boundary behaviour of `Crypto::ed25519_verify` as defined by the shared
//! `ui/main.rs` fixture. Closes #1263.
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
fn ed25519_verify_accepts_empty_inputs_without_panicking() {
    let signature: fn(&Crypto, &[u8], &[u8], &[u8]) = Crypto::ed25519_verify;
    signature(&Env.crypto(), &[], &[], &[]);
}

#[test]
fn ed25519_verify_accepts_representative_inputs_without_panicking() {
    let key = std::hint::black_box([1u8; 32]);
    let sig = std::hint::black_box([2u8; 64]);
    Env.crypto()
        .ed25519_verify(&key, b"representative message", &sig);
}
