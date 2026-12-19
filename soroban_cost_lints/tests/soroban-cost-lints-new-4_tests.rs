//! Pins the boundary behaviour of the `Map::new` stub in
//! `ui/instance_storage_for_unbounded_data.rs` (closes #1234).

#![allow(dead_code, unknown_lints, clippy::new_without_default)]

mod fixture {
    include!("../ui/instance_storage_for_unbounded_data.rs");
}

use fixture::soroban_sdk::Map;

#[test]
fn map_new_boundary_returns_zero_sized_empty_map() {
    let map: Map = Map::new();
    assert_eq!(
        std::mem::size_of_val(&map),
        0,
        "Map::new() must return a zero-sized (empty) Map value"
    );
}

#[test]
fn map_new_repeated_calls_return_zero_sized_values() {
    let first: Map = Map::new();
    let second: Map = Map::new();
    assert_eq!(std::mem::size_of_val(&first), 0);
    assert_eq!(std::mem::size_of_val(&second), 0);
}
