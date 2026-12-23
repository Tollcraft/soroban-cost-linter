//! Pins `Env::storage` from the shared `ui/main.rs` fixture. Closes #1247.

#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

#[rustfmt::skip]
#[path = "../ui/main.rs"]
mod main_fixture;

use main_fixture::soroban_sdk::{Env, storage::Storage};

#[test]
fn storage_with_no_arguments_returns_the_empty_handle() {
    let storage: Storage = Env.storage();
    assert_eq!(std::mem::size_of_val(&storage), 0);
}

#[test]
fn storage_from_a_cloned_env_keeps_a_representative_key_empty() {
    let storage = Env.clone().storage();
    let key = 7u32;

    assert_eq!(storage.instance().get::<u32, u32>(&key), None);
    assert_eq!(storage.persistent().get::<u32, u32>(&key), None);
    assert_eq!(storage.temporary().get::<u32, u32>(&key), None);

    storage.instance().set(&key, &42u32);
    storage.persistent().set(&key, &42u32);
    storage.temporary().set(&key, &42u32);

    assert_eq!(storage.instance().get::<u32, u32>(&key), None);
    assert_eq!(storage.persistent().get::<u32, u32>(&key), None);
    assert_eq!(storage.temporary().get::<u32, u32>(&key), None);
}
