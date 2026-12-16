//! Boundary behaviour of `DeterministicHasher::finish_hex`
//! (`cargo-cost-lint/src/cache.rs:30`), issue #1173.
//!
//! Issue premise correction: the ticket expects the boundary case (nothing
//! written) to produce "an empty string". It does not, and cannot: the
//! implementation is `format!("{:016x}", self.state)`, which always prints
//! exactly 16 characters. These tests pin the real contract, which is stronger
//! than emptiness - fixed width, zero padding, lowercase, and no state change.
//! If the formatter ever regressed from `{:016x}` to `{:x}`, the padding test
//! fails.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::DeterministicHasher;

/// FNV-1a 64-bit offset basis: the state of a hasher nothing was written to.
const OFFSET_BASIS_HEX: &str = "cbf29ce484222325";

fn hash_of(writes: &[&[u8]]) -> String {
    let mut hasher = DeterministicHasher::new();
    for bytes in writes {
        hasher.write_bytes(bytes);
    }
    hasher.finish_hex()
}

#[test]
fn the_boundary_input_returns_the_offset_basis_not_an_empty_string() {
    let hex = DeterministicHasher::new().finish_hex();

    assert_eq!(hex, OFFSET_BASIS_HEX);
    assert!(!hex.is_empty());
    assert_eq!(hex.len(), 16);
}

#[test]
fn output_is_always_lowercase_fixed_width_hex() {
    let cases = [
        (b"".as_slice(), OFFSET_BASIS_HEX),
        (b"a".as_slice(), "af63dc4c8601ec8c"),
        (b"hello".as_slice(), "a430d84680aabd0b"),
        (b"0".as_slice(), "af63ad4c86019caf"),
    ];
    for (bytes, expected) in cases {
        let hex = hash_of(&[bytes]);

        assert_eq!(hex, expected, "input {:?}", String::from_utf8_lossy(bytes));
        assert_eq!(hex.len(), 16);
        assert!(
            hex.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "{hex} is not lowercase hex"
        );
    }
}

#[test]
fn a_state_with_clear_high_bits_is_zero_padded_to_sixteen_chars() {
    // Inputs whose FNV state prints shorter than 16 digits without the `016`
    // width, so this is what catches a formatter change. Values measured
    // against the algorithm in cache.rs.
    let padded = [
        ("10", "07f89207b4ba08a4", 15),
        ("13900", "00f5898e9456454c", 14),
        ("98680", "0002ce23b3a76f4e", 13),
        ("218330", "000087e58bb3014e", 12),
    ];
    for (input, expected, unpadded_len) in padded {
        let mut hasher = DeterministicHasher::new();
        hasher.write_str(input);
        let hex = hasher.finish_hex();
        let raw = u64::from_str_radix(&hex, 16).expect("hex parses back");

        assert_eq!(hex, expected);
        assert_eq!(hex.len(), 16, "{input} lost its padding");
        // The same value without the width specifier is shorter, which is the
        // whole point of `{:016x}`.
        assert_eq!(format!("{raw:x}").len(), unpadded_len);
    }
}

#[test]
fn finish_hex_is_callable_repeatedly_without_changing_state() {
    let mut hasher = DeterministicHasher::new();
    hasher.write_bytes(b";diff_scope:");

    let first = hasher.finish_hex();
    let second = hasher.finish_hex();
    let third = hasher.finish_hex();

    assert_eq!(first, "2002fad2db1abe1c");
    assert_eq!(first, second);
    assert_eq!(second, third);

    // It stays `&self`: writing after a read continues from the same state.
    hasher.write_bytes(b"all");
    assert_eq!(hasher.finish_hex(), "775d7358b99eeb87");
    assert_eq!(
        hasher.finish_hex(),
        hash_of(&[b";diff_scope:all".as_slice()])
    );
}

#[test]
fn two_hashers_that_saw_the_same_bytes_report_the_same_hex() {
    let a = hash_of(&[b"absent".as_slice(), b";linter_version:", b"0.1.1"]);
    let b = hash_of(&[b"absent;linter_version:0.1.1".as_slice()]);

    assert_eq!(a, b);
    assert_eq!(a, "64c5507f185e7f42");
    assert_ne!(a, OFFSET_BASIS_HEX);
}
