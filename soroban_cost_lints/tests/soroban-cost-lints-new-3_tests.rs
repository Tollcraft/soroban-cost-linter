//! Pins the boundary behaviour of the `Vec::new` stub in
//! `ui/instance_storage_for_unbounded_data.rs` (closes #1233).

#![allow(dead_code, unknown_lints, clippy::new_without_default)]

mod fixture {
    include!("../ui/instance_storage_for_unbounded_data.rs");
}

use fixture::soroban_sdk::Vec;

#[test]
fn vec_new_boundary_returns_zero_sized_empty_vec() {
    let vec: Vec = Vec::new();
    assert_eq!(
        std::mem::size_of_val(&vec),
        0,
        "Vec::new() must return a zero-sized (empty) Vec value"
    );
}

#[test]
fn vec_new_repeated_calls_return_zero_sized_values() {
    let first: Vec = Vec::new();
    let second: Vec = Vec::new();
    assert_eq!(std::mem::size_of_val(&first), 0);
    assert_eq!(std::mem::size_of_val(&second), 0);
}
