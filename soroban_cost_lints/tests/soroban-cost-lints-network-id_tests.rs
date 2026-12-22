//! Pins the boundary behaviour of `Ledger::network_id` in the lint fixture
//! `ui/ledger_context_read_in_loop.rs`. Closes #1239.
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
fn network_id_with_no_arguments_returns_the_zeroed_id() {
    // Boundary input: no arguments. The empty network id is all zero bytes.
    let network_id: [u8; 32] = Env.ledger().network_id();
    assert_eq!(network_id, [0u8; 32]);
}

#[test]
fn network_id_stays_zeroed_for_a_representative_ledger() {
    // Representative non-boundary receiver: a ledger context obtained once and
    // read after another accessor, rather than the direct boundary call.
    let ledger = Env.ledger();
    let _ = ledger.protocol_version();
    assert_eq!(ledger.network_id(), [0u8; 32]);
    assert_eq!(ledger.network_id().len(), 32);
}
