//! Pins the boundary behaviour of `Storage::instance` as defined by the
//! `ui/discarded_storage_read.rs` fixture. Closes #1211.
//!
//! The function is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is mounted verbatim and these tests call the very definition the
//! lint is exercised against. The `.stderr` golden files only see its call
//! sites at compile time and would not notice a change in what it returns.

// The fixture carries `fn main`, unused cases and `allow`s naming our lints.
#[allow(unknown_lints, unused, clippy::all)]
#[rustfmt::skip]
#[path = "../ui/discarded_storage_read.rs"]
mod fixture;

use fixture::soroban_sdk::{
    Env,
    storage::{Instance, Storage},
};

#[test]
fn instance_with_no_arguments_returns_the_empty_handle() {
    // Spelling out the signature makes this stop compiling if it changes.
    let signature: fn(&Storage) -> Instance = Storage::instance;
    let instance = signature(&Env.storage());
    assert_eq!(
        std::mem::size_of_val(&instance),
        0,
        "the handle holds no data"
    );
    assert_eq!(instance.get::<u32, u32>(&0), None);
    assert!(!instance.has(&0u32));
}

#[test]
fn instance_stays_empty_after_a_write() {
    // A representative use: a value written through `set` is not readable back,
    // because the stub keeps no state.
    let instance = Env.storage().instance();
    instance.set(&7u32, &42u32);
    assert_eq!(instance.get::<u32, u32>(&7), None);
    assert!(!instance.has(&7u32));
}

#[test]
fn instance_does_not_share_state_with_the_other_namespaces() {
    let storage = Env.storage();
    storage.instance().set(&1u32, &1u32);
    assert_eq!(storage.persistent().get::<u32, u32>(&1), None);
    assert_eq!(storage.temporary().get::<u32, u32>(&1), None);
}
