//! Pins the boundary behaviour of `Env::storage` as defined by the
//! `ui/discarded_storage_read.rs` fixture. Closes #1210.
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

use fixture::soroban_sdk::{Env, storage::Storage};

#[test]
fn storage_with_no_arguments_returns_the_empty_handle() {
    // Spelling out the signature makes this stop compiling if it changes.
    let signature: fn(&Env) -> Storage = Env::storage;
    let storage = signature(&Env);
    assert_eq!(
        std::mem::size_of_val(&storage),
        0,
        "the handle holds no data"
    );
}

#[test]
fn storage_hands_out_three_empty_namespaces() {
    // A representative use: each of the namespaces `storage` opens starts empty.
    let storage = Env.storage();
    assert_eq!(storage.instance().get::<u32, u32>(&1), None);
    assert_eq!(storage.persistent().get::<u32, u32>(&1), None);
    assert_eq!(storage.temporary().get::<u32, u32>(&1), None);
    assert!(!storage.instance().has(&1u32));
    assert!(!storage.persistent().has(&1u32));
    assert!(!storage.temporary().has(&1u32));
}

#[test]
fn storage_is_the_same_empty_handle_on_every_call() {
    let first = Env.storage();
    first.persistent().set(&1u32, &99u32);
    // The stub records nothing, so a second handle sees nothing either.
    assert_eq!(Env.storage().persistent().get::<u32, u32>(&1), None);
}
