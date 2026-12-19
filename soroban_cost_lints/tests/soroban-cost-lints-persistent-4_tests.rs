//! Pins the boundary behaviour of `Env::storage().persistent()` in the lint fixture
//! `ui/instance_storage_for_unbounded_data.rs`. Closes #1231.
//!
//! The method is a stand-in inside a UI-test fixture, not production code: the
//! lint only needs its path and signature to resolve. The fixture is pulled in
//! with `include!` so these tests exercise that exact definition rather than a
//! copy, and stop compiling if its signature changes.

// The included fixture is deliberately written in shapes Clippy would flag.
#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/instance_storage_for_unbounded_data.rs");

#[test]
fn persistent_with_no_arguments_returns_the_empty_handle() {
    let persistent: soroban_sdk::storage::Persistent = Env.storage().persistent();
    assert_eq!(
        std::mem::size_of_val(&persistent),
        0,
        "the handle holds no data"
    );
    assert_eq!(persistent.get::<u32, u32>(&0), None);
    assert!(!persistent.has(&0u32));
}

#[test]
fn persistent_stays_empty_after_a_write() {
    // The stub records nothing: a representative key and value written through
    // `set` is still not readable back.
    let persistent = Env.storage().persistent();
    persistent.set(&7u32, &42u32);
    assert_eq!(persistent.get::<u32, u32>(&7), None);
    assert!(!persistent.has(&7u32));
}
