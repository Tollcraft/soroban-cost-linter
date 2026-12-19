//! Pins the boundary behaviour of the `Bytes::new` stub in
//! `ui/instance_storage_for_unbounded_data.rs` (closes #1235).

#![allow(dead_code, unknown_lints, clippy::new_without_default)]

mod fixture {
    include!("../ui/instance_storage_for_unbounded_data.rs");
}

use fixture::soroban_sdk::Bytes;

#[test]
fn bytes_new_boundary_returns_zero_sized_empty_bytes() {
    let bytes: Bytes = Bytes::new();
    assert_eq!(
        std::mem::size_of_val(&bytes),
        0,
        "Bytes::new() must return a zero-sized (empty) Bytes value"
    );
}

#[test]
fn bytes_new_repeated_calls_return_zero_sized_values() {
    let first: Bytes = Bytes::new();
    let second: Bytes = Bytes::new();
    assert_eq!(std::mem::size_of_val(&first), 0);
    assert_eq!(std::mem::size_of_val(&second), 0);
}
