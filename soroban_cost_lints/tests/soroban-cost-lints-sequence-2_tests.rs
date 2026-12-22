//! Pins the boundary behaviour of `Ledger::sequence` as defined by the shared
//! `ui/main.rs` fixture. Closes #1260.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is compiled in verbatim and these tests call the very definition the
//! lints are exercised against. The `.stderr` golden files only see its call
//! sites at compile time and would not notice a change in what it returns.

// The fixture carries `fn main`, unused cases and parameters, and `allow`s
// naming our lints.
#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

// `ui/main.rs` opens with inner attributes, which `include!` rejects, so it is
// mounted as a module instead.
#[rustfmt::skip]
#[path = "../ui/main.rs"]
mod main_fixture;

use main_fixture::soroban_sdk::{Env, ledger::Ledger};

#[test]
fn sequence_with_no_arguments_returns_zero() {
    let ledger = Ledger;
    assert_eq!(ledger.sequence(), 0);
}

#[test]
fn sequence_stays_zero_through_a_cloned_env() {
    let cloned = Env.clone();
    assert_eq!(cloned.ledger().sequence(), 0);
}
