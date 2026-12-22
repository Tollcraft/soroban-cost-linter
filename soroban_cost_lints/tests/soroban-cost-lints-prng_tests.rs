//! Pins the boundary behaviour of `Env::prng` as defined by the shared
//! `ui/main.rs` fixture. Closes #1251.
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

use main_fixture::soroban_sdk::{Env, prng::Prng};

#[test]
fn prng_with_no_arguments_returns_the_empty_prng_handle() {
    let signature: fn(&Env) -> Prng = Env::prng;
    let prng = signature(&Env);
    assert_eq!(std::mem::size_of_val(&prng), 0);
    assert_eq!(prng.u64_in_range(0, 0), 0);
}

#[test]
fn prng_from_a_cloned_env_returns_zero_for_a_representative_range() {
    let env = Env.clone();
    let prng: Prng = env.prng();
    assert_eq!(prng.u64_in_range(0, 100), 0);
    assert_eq!(prng.u64_in_range(1_000, 1_000_000), 0);
}
