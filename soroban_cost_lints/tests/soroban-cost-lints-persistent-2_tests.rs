//! Pins the boundary behaviour of `persistent` in the `duplicate_storage_key_construction` UI fixture.
//! Closes #1216.

#[allow(unknown_lints, unused, clippy::all)]
#[rustfmt::skip]
#[path = "../ui/duplicate_storage_key_construction.rs"]
mod fixture;

use fixture::soroban_sdk::{Env, storage::Persistent};

#[test]
fn persistent_returns_an_empty_handle() {
    let handle: Persistent = Env.storage().persistent();

    assert_eq!(std::mem::size_of_val(&handle), 0);
}

#[test]
fn persistent_handle_retains_nothing_written_to_it() {
    let handle = Env.storage().persistent();

    handle.set(&7u32, &42u32);

    assert_eq!(handle.get::<u32, u32>(&7), None);
}
