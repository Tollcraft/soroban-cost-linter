//! Pins the boundary behaviour of `Env::storage()` in the lint fixture
//! `ui/instance_storage_for_unbounded_data.rs`. Closes #1229.
//!
//! The method is a stand-in inside a UI-test fixture, not production code: the
//! lint only needs its path and signature to resolve. The fixture is pulled in
//! with `include!` so these tests exercise that exact definition rather than a
//! copy, and stop compiling if its signature changes.

// The included fixture is deliberately written in shapes Clippy would flag.
#![allow(dead_code, unknown_lints, clippy::all)]

include!("../ui/instance_storage_for_unbounded_data.rs");

#[test]
fn storage_with_no_arguments_returns_the_empty_handle() {
    let storage: soroban_sdk::storage::Storage = Env.storage();
    assert_eq!(
        std::mem::size_of_val(&storage),
        0,
        "the handle holds no data"
    );
}

#[test]
fn storage_from_a_cloned_env_reaches_all_three_tiers_and_they_are_empty() {
    let env = Env;
    let key = 1u32;
    assert!(!env.clone().storage().instance().has(&key));
    assert!(!env.clone().storage().persistent().has(&key));
    assert!(!env.clone().storage().temporary().has(&key));
}
