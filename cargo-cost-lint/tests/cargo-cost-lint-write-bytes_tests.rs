//! Boundary behaviour of `DeterministicHasher::write_bytes`
//! (`cargo-cost-lint/src/cache.rs:19`), issue #1171.
//!
//! The hasher tests already in `src/cache.rs` only compare two hashers against
//! each other (`write_bytes(b"hello")` vs `write_str("hello")`), so a change to
//! the offset basis or the FNV prime moves both sides of every assertion and
//! still passes. The pins below are absolute values, measured against the
//! algorithm as written in the source, so they fail when the constants change.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::DeterministicHasher;

/// FNV-1a 64-bit offset basis, i.e. what an untouched hasher reports.
const OFFSET_BASIS_HEX: &str = "cbf29ce484222325";

fn hash(bytes: &[u8]) -> String {
    let mut hasher = DeterministicHasher::new();
    hasher.write_bytes(bytes);
    hasher.finish_hex()
}

#[test]
fn the_boundary_input_an_empty_slice_is_a_no_op() {
    let untouched = DeterministicHasher::new();
    let mut emptied = DeterministicHasher::new();
    emptied.write_bytes(&[]);

    assert_eq!(emptied.finish_hex(), untouched.finish_hex());
    assert_eq!(emptied.finish_hex(), OFFSET_BASIS_HEX);
}

#[test]
fn an_empty_slice_never_changes_state_even_after_content() {
    let mut with_content = DeterministicHasher::new();
    with_content.write_bytes(b"cache_key_format:v2");

    let mut padded = DeterministicHasher::new();
    padded.write_bytes(b"cache_key_format:v2");
    for _ in 0..8 {
        padded.write_bytes(&[]);
    }

    assert_eq!(padded.finish_hex(), with_content.finish_hex());
}

#[test]
fn a_single_zero_byte_is_not_the_same_as_the_empty_slice() {
    // The loop mixes every byte, including 0x00, so the empty slice and one
    // NUL byte are different inputs. If the loop ever skipped zero bytes the
    // two would collapse and this test would catch it.
    assert_eq!(hash(b""), OFFSET_BASIS_HEX);
    assert_eq!(hash(&[0u8]), "af63bd4c8601b7df");
    assert_ne!(hash(&[0u8]), hash(b""));
    assert_eq!(hash(&[0u8; 4]), "4d25767f9dce13f5");
}

#[test]
fn the_non_boundary_input_matches_the_published_fnv_1a_vectors() {
    assert_eq!(hash(b"a"), "af63dc4c8601ec8c");
    assert_eq!(hash(b"hello"), "a430d84680aabd0b");
    assert_eq!(hash(b"cache_key_format:v2"), "2590bede72420331");
}

#[test]
fn writes_are_incremental_across_call_boundaries() {
    let mut whole = DeterministicHasher::new();
    whole.write_bytes(b"cache_key_format:v2;");

    let mut chunks = DeterministicHasher::new();
    for chunk in [b"cache_".as_slice(), b"key_", b"format", b":v2;"] {
        chunks.write_bytes(chunk);
    }

    assert_eq!(whole.finish_hex(), chunks.finish_hex());
    assert_eq!(whole.finish_hex(), hash(b"cache_key_format:v2;"));
    // An empty final chunk is allowed at any position, including the end.
    chunks.write_bytes(&[]);
    assert_eq!(whole.finish_hex(), chunks.finish_hex());
}

#[test]
fn high_and_low_bytes_are_all_mixed_in() {
    // 0x00, 0x7f and 0xff sit at the edges of the byte range, and the full
    // 0..=255 sweep pins that no byte value is treated specially.
    assert_eq!(hash(&[0xff, 0x00, 0x7f]), "f920b41be415ae2f");
    let sweep: Vec<u8> = (0u32..=255).map(|v| v as u8).collect();
    assert_eq!(hash(&sweep), "4242dc5249c33625");
}

#[test]
fn a_large_input_completes_without_panic_and_equals_chunked_writes() {
    let big = vec![0xa5u8; 1 << 20];
    let whole = hash(&big);
    assert_eq!(whole.len(), 16);

    let mut chunked = DeterministicHasher::new();
    for part in big.chunks(4096) {
        chunked.write_bytes(part);
    }
    assert_eq!(chunked.finish_hex(), whole);
}

#[test]
fn write_str_and_write_bytes_stay_equivalent_for_the_empty_case() {
    let mut via_str = DeterministicHasher::new();
    via_str.write_str("");
    let mut via_bytes = DeterministicHasher::new();
    via_bytes.write_bytes(b"");

    assert_eq!(via_str.finish_hex(), via_bytes.finish_hex());
    assert_eq!(via_str.finish_hex(), OFFSET_BASIS_HEX);
}
