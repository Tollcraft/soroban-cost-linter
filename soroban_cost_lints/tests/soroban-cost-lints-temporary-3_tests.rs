//! Pins the boundary behaviour of the `temporary` stub in
//! `ui/instance_storage_for_unbounded_data.rs` (closes #1232).

#![allow(dead_code, unknown_lints, clippy::new_without_default)]

mod fixture {
    include!("../ui/instance_storage_for_unbounded_data.rs");
}

use fixture::soroban_sdk::{Env, storage::Storage, storage::Temporary};

#[test]
fn temporary_boundary_returns_zero_sized_temporary() {
    let storage = Storage;
    let temporary: Temporary = storage.temporary();
    assert_eq!(
        std::mem::size_of_val(&temporary),
        0,
        "temporary() must return a zero-sized (empty) Temporary value"
    );
}

#[test]
fn temporary_from_env_storage_returns_zero_sized_temporary() {
    let env = Env;
    let temporary: Temporary = env.storage().temporary();
    assert_eq!(
        std::mem::size_of_val(&temporary),
        0,
        "temporary() through Env::storage() must also return the empty Temporary value"
    );
}
