//! Pins the boundary behaviour of `Env::host` as defined by the
//! `ui/host_in_loop.rs` fixture. Closes #1226.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is included verbatim and these tests call the very definition the
//! lint is exercised against. The `.stderr` golden file only sees its call
//! sites at compile time and would not notice a change in what it returns.

// The fixture carries `fn main`, unused cases and `allow`s naming our lints.
#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/host_in_loop.rs");

#[test]
fn host_with_no_arguments_returns_the_empty_host_handle() {
    // Boundary: the receiver is the only input. The result is the zero-sized
    // `Host` handle, carrying no state.
    let signature: fn(&Env) -> soroban_env_host::Host = Env::host;
    let host = signature(&Env);
    assert_eq!(std::mem::size_of_val(&host), 0);
}

#[test]
fn host_returns_a_usable_handle_from_a_cloned_env_across_calls() {
    // Non-boundary: a cloned environment, called repeatedly, as the fixture's
    // loop cases do. Every handle exposes both `Host` methods the lint names.
    let env = Env.clone();
    for _ in 0..3 {
        let host: soroban_env_host::Host = env.host();
        host.invoke_contract();
        host.budget_cloned();
    }
}
