//! Pins the boundary behaviour of `Vec::contains` in the lint fixture
//! `ui/linear_scan_in_loop.rs`. Closes #1240.
//!
//! The method is a stand-in for the SDK container inside a UI-test fixture, not
//! production code: the `linear_scan_in_loop` lint only needs its path and
//! signature to resolve. The fixture is mounted as a module so these tests call
//! the exact definition the lint is exercised against, and they stop compiling
//! if its signature changes.

// The fixture carries `fn main`, unused cases and `allow`s naming our lints.
#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

#[rustfmt::skip]
#[path = "../ui/linear_scan_in_loop.rs"]
mod fixture;

use fixture::soroban_sdk::vec::Vec;

#[test]
fn contains_on_an_empty_vec_returns_false() {
    // Boundary input: a vec with no elements, scanned for the zero value.
    let empty: Vec<i32> = Vec::with_capacity(0);
    assert!(!empty.contains(&0));
}

#[test]
fn contains_on_a_populated_vec_returns_false() {
    // Representative non-boundary inputs: the stub container holds real
    // elements, but the scan still reports no match.
    let values: Vec<i32> = Vec(vec![10, 20, 30]);
    assert!(!values.contains(&20));
    assert!(!values.contains(&i32::MAX));
}
