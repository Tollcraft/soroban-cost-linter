//! Pins `Storage::persistent` from the `ui/loop_invariant_storage_access.rs`
//! fixture. Closes #1245.

#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/loop_invariant_storage_access.rs");

#[test]
fn persistent_with_no_arguments_returns_the_empty_handle() {
    let persistent: soroban_sdk::storage::Persistent = Env.storage().persistent();
    assert_eq!(std::mem::size_of_val(&persistent), 0);
}

#[test]
fn persistent_remains_empty_for_a_representative_key() {
    let persistent = Env.storage().persistent();
    assert_eq!(persistent.get::<u32, u32>(&7), None);
    assert!(!persistent.has(&7u32));

    persistent.set(&7u32, &42u32);
    assert_eq!(persistent.get::<u32, u32>(&7), None);
    assert!(!persistent.has(&7u32));
}
