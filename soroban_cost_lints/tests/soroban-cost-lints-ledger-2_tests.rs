//! Pins `Env::ledger` from the shared `ui/main.rs` fixture. Closes #1248.

#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

#[rustfmt::skip]
#[path = "../ui/main.rs"]
mod main_fixture;

use main_fixture::soroban_sdk::{Env, ledger::Ledger};

#[test]
fn ledger_with_no_arguments_returns_the_empty_ledger_value() {
    let ledger: Ledger = Env.ledger();
    assert_eq!(std::mem::size_of_val(&ledger), 0);
    assert_eq!(ledger.sequence(), 0);
}

#[test]
fn ledger_from_a_cloned_env_keeps_a_representative_sequence_at_zero() {
    let ledger = Env.clone().ledger();
    assert_eq!(ledger.sequence(), 0);
}
