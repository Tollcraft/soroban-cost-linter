//! Pins the boundary behaviour of `Env::ledger` in the lint fixture
//! `ui/ledger_context_read_in_loop.rs`. Closes #1236.
//!
//! The method is a stand-in for the SDK accessor inside a UI-test fixture, not
//! production code: the `ledger_context_read_in_loop` lint only needs its path
//! and signature to resolve. The fixture is mounted as a module so these tests
//! call the exact definition the lint is exercised against, and they stop
//! compiling if its signature changes.

// The fixture carries `fn main`, unused cases and `allow`s naming our lints.
#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

#[rustfmt::skip]
#[path = "../ui/ledger_context_read_in_loop.rs"]
mod fixture;

use fixture::soroban_sdk::Env;
use fixture::soroban_sdk::ledger::Ledger;

#[test]
fn ledger_with_no_arguments_returns_the_empty_ledger_value() {
    // Boundary input: no arguments. The stub ledger holds no data, so it is a
    // zero-sized value whose accessors all report their zero value.
    let ledger: Ledger = Env.ledger();
    assert_eq!(std::mem::size_of_val(&ledger), 0);
    assert_eq!(ledger.sequence(), 0);
    assert_eq!(ledger.timestamp(), 0);
    assert_eq!(ledger.network_id(), [0u8; 32]);
    assert_eq!(ledger.protocol_version(), 0);
    assert_eq!(ledger.max_live_until_ledger(), 0);
}

#[test]
fn ledger_from_a_representative_env_matches_the_boundary_value() {
    // Representative non-boundary input: a bound `Env` value, read more than
    // once. Each call still yields the same empty ledger context.
    let env = Env;
    let first = env.ledger();
    let second = Env.ledger();
    assert_eq!(
        std::mem::size_of_val(&first),
        std::mem::size_of_val(&second),
        "both calls return the empty ledger value"
    );
    assert_eq!(first.timestamp(), second.timestamp());
    assert_eq!(first.protocol_version(), second.protocol_version());
}
