//! Pins the boundary behaviour of `instance` in the `duplicate_storage_key_construction` UI fixture.
//! Closes #1215.

#[allow(unknown_lints, unused, clippy::all)]
#[rustfmt::skip]
#[path = "../ui/duplicate_storage_key_construction.rs"]
mod fixture;

use fixture::soroban_sdk::{Env, storage::Instance};

#[test]
fn instance_returns_an_empty_handle() {
    let handle: Instance = Env.storage().instance();

    assert_eq!(std::mem::size_of_val(&handle), 0);
}

#[test]
fn instance_handle_retains_nothing_written_to_it() {
    let handle = Env.storage().instance();

    handle.set(&7u32, &42u32);

    assert_eq!(handle.get::<u32, u32>(&7), None);
}
