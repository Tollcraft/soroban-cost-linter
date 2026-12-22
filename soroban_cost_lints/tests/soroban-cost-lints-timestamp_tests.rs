//! Pins the boundary behaviour of `Ledger::timestamp` in the lint fixture
//! `ui/ledger_context_read_in_loop.rs`. Closes #1238.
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
fn timestamp_with_no_arguments_returns_zero() {
    // Boundary input: no arguments. The stub always reports ledger 0.
    let timestamp: u64 = Env.ledger().timestamp();
    assert_eq!(timestamp, 0);
}

#[test]
fn timestamp_stays_zero_for_a_representative_ledger() {
    // Representative non-boundary receiver: a ledger context obtained once and
    // read after another accessor, rather than the direct boundary call.
    let ledger = Env.ledger();
    let _ = ledger.sequence();
    assert_eq!(ledger.timestamp(), 0);
    assert_eq!(ledger.timestamp(), 0u64);
}
