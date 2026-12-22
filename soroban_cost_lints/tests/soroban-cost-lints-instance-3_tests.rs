//! Pins the boundary behaviour of `instance` in the `extend_ttl_in_loop` UI fixture.
//! Closes #1219.

#[allow(unknown_lints, unused, clippy::all)]
#[rustfmt::skip]
#[path = "../ui/extend_ttl_in_loop.rs"]
mod fixture;

use fixture::soroban_sdk::{Env, storage::Instance};

#[test]
fn instance_returns_an_empty_handle() {
    let handle: Instance = Env.storage().instance();

    assert_eq!(std::mem::size_of_val(&handle), 0);
}

#[test]
fn instance_handle_retains_nothing_after_a_write_and_ttl_extension() {
    let handle = Env.storage().instance();

    handle.set(&7u32, &42u32);
    handle.extend_ttl(100, 1000);

    assert_eq!(handle.get::<u32, u32>(&7), None);
    assert!(!handle.has(&7u32));
}
