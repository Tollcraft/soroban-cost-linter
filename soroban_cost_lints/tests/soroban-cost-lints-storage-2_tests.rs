//! Pins the boundary behaviour of `storage` in the `duplicate_storage_key_construction` UI fixture.
//! Closes #1214.

#[allow(unknown_lints, unused, clippy::all)]
#[rustfmt::skip]
#[path = "../ui/duplicate_storage_key_construction.rs"]
mod fixture;

use fixture::soroban_sdk::{Env, storage::Storage};

#[test]
fn storage_returns_an_empty_handle() {
    let storage: Storage = Env.storage();

    assert_eq!(std::mem::size_of_val(&storage), 0);
}

#[test]
fn storage_from_a_cloned_env_reaches_stores_that_retain_nothing() {
    let storage = Env.clone().storage();

    storage.instance().set(&7u32, &42u32);
    storage.persistent().set(&7u32, &42u32);

    assert_eq!(storage.instance().get::<u32, u32>(&7), None);
    assert_eq!(storage.persistent().get::<u32, u32>(&7), None);
}
