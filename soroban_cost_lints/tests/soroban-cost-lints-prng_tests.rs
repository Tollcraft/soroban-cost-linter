//! Pins the boundary behaviour of `Env::prng` as defined by the shared
//! `ui/main.rs` fixture. Closes #1251.
//!
//! The accessor is a stand-in for the SDK method inside a UI fixture, so the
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
fn prng_with_no_arguments_returns_an_empty_handle() {
    let signature: fn(&Env) -> Prng = Env::prng;
    let prng = signature(&Env);

    assert_eq!(std::mem::size_of_val(&prng), 0);
}

#[test]
fn prng_from_a_cloned_env_draws_the_zeroed_stub_value_in_any_range() {
    let prng = Env.clone().prng();
    let (low, high) = std::hint::black_box((10u64, 1_000u64));

    assert_eq!(prng.u64_in_range(low, high), 0);
    assert_eq!(prng.u64_in_range(0, u64::MAX), 0);
}
