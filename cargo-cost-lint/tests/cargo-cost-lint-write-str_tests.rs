//! Boundary pin for `DeterministicHasher::write_str` (`cargo-cost-lint/src/cache.rs`),
//! issue #1223.
//!
//! #1223 names `storage` in `soroban_cost_lints/ui/float_arithmetic_in_contract.rs` — a path
//! that no longer exists on `main`, and which (like the other UI fixtures) would not be
//! linkable even if it did. Per the repository's precedent for these fixture-targeted issues
//! (#1293, #1298), this pins a real, currently-untested `cargo-cost-lint` function instead.
//!
//! The boundary input is the empty string: it feeds no bytes, so the hasher stays at the
//! FNV-1a 64-bit offset basis — byte-for-byte identical to a hasher that was never written
//! to. `write_str` must also be exactly equivalent to `write_bytes` over the string's UTF-8
//! bytes.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::DeterministicHasher;

/// The FNV-1a 64-bit offset basis, formatted as 16 lowercase hex digits.
const OFFSET_BASIS_HEX: &str = "cbf29ce484222325";

#[test]
fn write_str_boundary_empty_leaves_offset_basis() {
    let mut written = DeterministicHasher::new();
    written.write_str("");

    let untouched = DeterministicHasher::new();
    assert_eq!(
        written.finish_hex(),
        untouched.finish_hex(),
        "writing the empty string must not change the state"
    );
    assert_eq!(written.finish_hex(), OFFSET_BASIS_HEX);
}

#[test]
fn write_str_matches_write_bytes_and_moves_off_the_basis() {
    let mut via_str = DeterministicHasher::new();
    via_str.write_str("abc");

    let mut via_bytes = DeterministicHasher::new();
    via_bytes.write_bytes(b"abc");

    assert_eq!(
        via_str.finish_hex(),
        via_bytes.finish_hex(),
        "write_str must equal write_bytes over the UTF-8 bytes"
    );
    assert_ne!(
        via_str.finish_hex(),
        OFFSET_BASIS_HEX,
        "a non-empty write must move off the offset basis"
    );
}
