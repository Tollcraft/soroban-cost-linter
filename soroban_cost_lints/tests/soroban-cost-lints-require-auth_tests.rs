//! Pins the boundary behaviour of `Address::require_auth` as defined by the
//! `ui/contract_call_in_loop.rs` fixture. Closes #1205.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is included verbatim and these tests call the very definition the
//! lint is exercised against. The `.stderr` golden files only see its call
//! sites at compile time and would not notice a change in what it returns.

// The fixture carries `fn main`, unused cases and `allow`s naming our lints.
#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/contract_call_in_loop.rs");

#[test]
fn require_auth_completes_and_returns_unit() {
    let signature: fn(&soroban_sdk::Address) = soroban_sdk::Address::require_auth;
    signature(&soroban_sdk::Address);
}

#[test]
fn require_auth_completes_repeatedly_on_the_current_contract_address() {
    let address = Env.current_contract_address();
    for _ in 0..3 {
        address.require_auth();
    }
}
