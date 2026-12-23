//! Pins the boundary behaviour of `Vec::position` as defined by the shared
//! `ui/main.rs` fixture. Closes #1241.
//!
//! The fixture method was originally carried by `ui/linear_scan_in_loop.rs`;
//! after that fixture was reconciled with the Soroban SDK surface, the mock
//! `Vec::position` lives in the shared `ui/main.rs` harness. Both this stub and
//! its call sites are exercised through that definition.

// The fixture carries `fn main`, unused cases and parameters, and `allow`s
// naming our lints.
#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

// `ui/main.rs` opens with inner attributes, which `include!` rejects, so it is
// mounted as a module instead.
#[rustfmt::skip]
#[path = "../ui/main.rs"]
mod main_fixture;

use main_fixture::soroban_sdk::vec::Vec;

fn empty_vec<T>() -> Vec<T> {
    // The mock vector is a zero-sized `PhantomData` holder with no public
    // constructor; its only valid value is the all-zero representation.
    unsafe { std::mem::zeroed() }
}

#[test]
fn position_on_empty_boundary_vec_returns_none() {
    let vec: Vec<u32> = empty_vec();
    let found: Option<usize> = vec.position(|_| true);
    assert_eq!(found, None);
}

#[test]
fn position_with_representative_predicate_returns_none() {
    let vec: Vec<u32> = empty_vec();
    let target = std::hint::black_box(42u32);
    let found = vec.position(|item| *item == target);
    assert_eq!(found, None);
}
