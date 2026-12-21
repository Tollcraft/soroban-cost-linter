//! Pins the boundary behaviour of `Host::invoke_contract` as defined by the
//! `ui/host_in_loop.rs` fixture. Closes #1227.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is included verbatim and these tests call the very definition the
//! lint is exercised against. The `.stderr` golden file only sees its call
//! sites at compile time and would not notice a change in what it returns.

// The fixture carries `fn main`, unused cases and `allow`s naming our lints.
#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/host_in_loop.rs");

#[test]
fn invoke_contract_with_no_arguments_completes_and_returns_unit() {
    // Boundary: no arguments beyond the receiver. It completes without
    // panicking and returns `()`.
    let signature: fn(&soroban_env_host::Host) = soroban_env_host::Host::invoke_contract;
    signature(&soroban_env_host::Host);
}

#[test]
fn invoke_contract_completes_repeatedly_on_a_host_taken_from_env() {
    // Non-boundary: the call shape the fixture's loop cases use, a host taken
    // from an `Env`, invoked several times in a row.
    let host = Env.host();
    for _ in 0..3 {
        host.invoke_contract();
    }
}
