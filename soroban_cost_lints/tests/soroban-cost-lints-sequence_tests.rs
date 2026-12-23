//! Pins the boundary behaviour of `Ledger::sequence` in the lint fixture
//! `ui/ledger_context_read_in_loop.rs`. Closes #1237.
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

#[test]
fn sequence_with_no_arguments_returns_zero() {
    // Boundary input: no arguments. The stub always reports sequence 0.
    let sequence: u32 = Env.ledger().sequence();
    assert_eq!(sequence, 0);
}

#[test]
fn sequence_stays_zero_across_loop_reads_of_a_bound_ledger() {
    // `sequence` takes no arguments, so the representative non-boundary case
    // varies the receiver instead: a ledger bound from a cloned `Env` and read
    // on every iteration, the shape the lint reports.
    let env = Env.clone();
    let ledger = env.ledger();
    for _ in 0..3 {
        assert_eq!(ledger.sequence(), 0);
    }
}
