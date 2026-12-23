//! Pins the boundary behaviour of `Env::storage` in the
//! `ui/loop_invariant_storage_access.rs` fixture. Closes #1243.

// The fixture carries `fn main`, unused cases and parameters, and `allow`s
// naming our lints.
#![allow(
    dead_code,
    unused_variables,
    unused_assignments,
    unknown_lints,
    clippy::all
)]

#[rustfmt::skip]
#[path = "../ui/loop_invariant_storage_access.rs"]
mod fixture;

use fixture::soroban_sdk::{Env, storage::Storage};

#[test]
fn storage_with_no_arguments_returns_the_empty_handle() {
    let signature: fn(&Env) -> Storage = Env::storage;
    let storage = signature(&Env);

    assert_eq!(std::mem::size_of_val(&storage), 0);
    assert!(!storage.instance().has(&0u32));
    assert!(!storage.persistent().has(&0u32));
    assert!(!storage.temporary().has(&0u32));
}

#[test]
fn storage_from_a_cloned_env_reaches_representative_tiers_that_retain_nothing() {
    let env = Env;
    let storage: Storage = env.clone().storage();
    let key = std::hint::black_box(7u32);

    storage.instance().set(&key, &42u32);
    storage.persistent().set(&key, &42u32);

    assert_eq!(storage.instance().get::<u32, u32>(&key), None);
    assert_eq!(storage.persistent().get::<u32, u32>(&key), None);
    assert!(!storage.temporary().has(&key));
}
