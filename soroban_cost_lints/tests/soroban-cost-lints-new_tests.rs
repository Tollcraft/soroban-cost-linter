//! Pins the boundary behaviour of `new` in the `duplicate_storage_key_construction` UI fixture.
//! Closes #1217.

#[allow(unknown_lints, unused, clippy::all)]
#[rustfmt::skip]
#[path = "../ui/duplicate_storage_key_construction.rs"]
mod fixture;

use fixture::soroban_sdk::{Env, Symbol};

#[test]
fn new_with_an_empty_string_returns_an_empty_symbol() {
    let symbol: Symbol = Symbol::new(&Env, "");

    assert_eq!(std::mem::size_of_val(&symbol), 0);
}

#[test]
fn new_with_a_name_keeps_nothing_from_it() {
    let symbol: Symbol = Symbol::new(&Env, "balance");

    assert_eq!(std::mem::size_of_val(&symbol), 0);
}
