//! Pins the boundary behaviour of `Env::host` as defined by the shared
//! `ui/main.rs` fixture. Closes #1249.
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

use main_fixture::soroban_sdk::{Env, host::Host};

#[test]
fn host_with_no_arguments_returns_the_empty_host_handle() {
    let signature: fn(&Env) -> Host = Env::host;
    let host = signature(&Env);
    assert_eq!(std::mem::size_of_val(&host), 0);
    host.invoke_contract();
    host.invoke_static();
    host.budget_cloned();
}

#[test]
fn host_from_a_cloned_env_returns_a_usable_empty_host_handle() {
    let env = Env.clone();
    let host: Host = env.host();
    assert_eq!(std::mem::size_of_val(&host), 0);
    for _ in 0..3 {
        env.host().invoke_static();
    }
}
