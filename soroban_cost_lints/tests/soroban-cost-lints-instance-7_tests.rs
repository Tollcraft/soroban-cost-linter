//! Pins the boundary behaviour of `Storage::instance` as defined by the shared
//! `ui/main.rs` fixture. Closes #1257.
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

use main_fixture::soroban_sdk::{Env, storage::Instance, storage::Storage};

#[test]
fn instance_with_no_arguments_returns_the_empty_handle() {
    let instance: Instance = Storage.instance();
    assert_eq!(
        std::mem::size_of_val(&instance),
        0,
        "the fixture's Instance stub must stay a zero-sized handle"
    );
    assert_eq!(instance.get::<u32, u32>(&0u32), None);
    assert!(!instance.has(&0u32));
}

#[test]
fn instance_handle_retains_nothing_written_to_it() {
    let instance = Env.storage().instance();
    instance.set(&7u32, &42u32);

    assert_eq!(instance.get::<u32, u32>(&7u32), None);
    assert!(!instance.has(&7u32));
}
