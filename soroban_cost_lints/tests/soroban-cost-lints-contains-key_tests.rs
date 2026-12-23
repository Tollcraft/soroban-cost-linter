//! Pins the boundary behaviour of `Map::contains_key` in the
//! `ui/linear_scan_in_loop.rs` fixture. Closes #1242.

// The fixture carries `fn main`, unused cases and parameters, and `allow`s
// naming our lints.
#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

#[rustfmt::skip]
#[path = "../ui/linear_scan_in_loop.rs"]
mod fixture;

use fixture::soroban_sdk::map::Map;

#[test]
fn contains_key_with_zero_boundary_key_returns_false() {
    let map: Map<u32, u32> = Map::new();
    assert!(!map.contains_key(&0u32));
}

#[test]
fn contains_key_with_representative_key_returns_false() {
    let map: Map<u32, u32> = Map::new();
    let key = std::hint::black_box(42u32);
    assert!(!map.contains_key(&key));
}
