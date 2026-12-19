//! Pins the boundary behaviour of `temporary` in the `discarded_storage_read` UI fixture.
//! Closes #1213.

#[allow(unknown_lints, unused, clippy::all)]
#[rustfmt::skip]
#[path = "../ui/discarded_storage_read.rs"]
mod fixture;

use fixture::soroban_sdk::{Env, storage::Temporary};

#[test]
fn temporary_returns_an_empty_handle() {
    let handle: Temporary = Env.storage().temporary();

    assert_eq!(std::mem::size_of_val(&handle), 0);
}

#[test]
fn temporary_handle_retains_nothing_written_to_it() {
    let handle = Env.storage().temporary();

    handle.set(&7u32, &42u32);

    assert_eq!(handle.get::<u32, u32>(&7), None);
    assert!(!handle.has(&7u32));
}
