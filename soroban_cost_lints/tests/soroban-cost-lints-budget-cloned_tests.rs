//! Pins the boundary behaviour of `Env::host().budget_cloned()` in the lint fixture
//! `ui/host_in_loop.rs`. Closes #1228.
//!
//! The method is a stand-in inside a UI-test fixture, not production code: the
//! lint only needs its path and signature to resolve. The fixture is pulled in
//! with `include!` so these tests exercise that exact definition rather than a
//! copy, and stop compiling if its signature changes.

// The included fixture is deliberately written in shapes Clippy would flag.
#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/host_in_loop.rs");

#[test]
fn budget_cloned_with_no_arguments_completes_and_returns_unit() {
    let host: soroban_env_host::Host = Env.host();
    let out: () = host.budget_cloned();
    assert_eq!(out, ());
}

#[test]
fn budget_cloned_can_be_called_repeatedly_on_a_cloned_env() {
    // The shape the fixture itself warns about: the call inside a loop.
    let env = Env;
    let mut completed = 0;
    for _ in 0..10 {
        env.clone().host().budget_cloned();
        completed += 1;
    }
    assert_eq!(completed, 10);
}
