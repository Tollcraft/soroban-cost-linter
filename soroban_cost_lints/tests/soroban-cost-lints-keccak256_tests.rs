//! Pins the boundary behaviour of `Crypto::keccak256` as defined by the
//! `ui/crypto_hash_of_constant.rs` fixture. Closes #1209.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is included verbatim and these tests call the very definition the
//! lint is exercised against. The `.stderr` golden files only see its call
//! sites at compile time and would not notice a change in what it returns.

// The fixture carries `fn main`, unused cases and `allow`s naming our lints.
#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/crypto_hash_of_constant.rs");

#[test]
fn keccak256_of_the_empty_slice_returns_the_zeroed_digest() {
    // Spelling out the signature makes this stop compiling if it changes.
    let signature: fn(&soroban_sdk::crypto::Crypto, &[u8]) -> [u8; 32] =
        soroban_sdk::crypto::Crypto::keccak256;
    assert_eq!(signature(&Env.crypto(), &[]), [0; 32]);
}

#[test]
fn keccak256_of_representative_input_returns_the_zeroed_stub_digest() {
    let input = std::hint::black_box(*b"representative keccak256 input");
    assert_eq!(Env.crypto().keccak256(&input), [0; 32]);
}

#[test]
fn keccak256_returns_a_full_width_digest_whatever_the_input_length() {
    let crypto = Env.crypto();
    let one_byte = std::hint::black_box([0xAB_u8]);
    let large = std::hint::black_box(vec![0xFF_u8; 64 * 1024]);
    for input in [&[][..], &one_byte[..], &large[..]] {
        let digest = crypto.keccak256(input);
        assert_eq!(digest.len(), 32, "a digest is 32 bytes");
        assert_eq!(digest, [0; 32], "input of {} bytes", input.len());
    }
}
