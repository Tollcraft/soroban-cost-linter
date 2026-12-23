//! Pins the boundary behaviour of `Storage::instance` in the
//! `ui/loop_invariant_storage_access.rs` fixture. Closes #1244.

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

use fixture::soroban_sdk::{Env, storage::Instance, storage::Storage};

#[test]
fn instance_with_no_arguments_returns_the_empty_handle() {
    let storage: Storage = Env.storage();
    let signature: fn(&Storage) -> Instance = Storage::instance;
    let instance = signature(&storage);

    assert_eq!(std::mem::size_of_val(&instance), 0);
    assert_eq!(instance.get::<u32, u32>(&0u32), None);
    assert!(!instance.has(&0u32));
}

#[test]
fn instance_handle_retains_nothing_written_through_representative_key() {
    let instance: Instance = Env.storage().instance();
    let key = std::hint::black_box(7u32);

    instance.set(&key, &42u32);

    assert_eq!(instance.get::<u32, u32>(&key), None);
    assert!(!instance.has(&key));
}
