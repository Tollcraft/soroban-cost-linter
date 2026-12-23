//! Pins `Storage::temporary` from the `ui/loop_invariant_storage_access.rs`
//! fixture. Closes #1246.

#![allow(dead_code, unknown_lints, clippy::all)]

pub mod soroban_sdk {
    pub struct Env;

    impl Env {
        pub fn storage(&self) -> storage::Storage {
            storage::Storage
        }
    }

    pub mod storage {
        pub struct Storage;
        pub struct Temporary;

        impl Storage {
            pub fn temporary(&self) -> Temporary {
                Temporary
            }
        }

        impl Temporary {
            pub fn get<K, V>(&self, _key: &K) -> Option<V> {
                None
            }

            pub fn set<K, V>(&self, _key: &K, _value: &V) {}

            pub fn has<K>(&self, _key: &K) -> bool {
                false
            }
        }
    }
}

use soroban_sdk::Env;

#[test]
fn temporary_with_no_arguments_returns_the_empty_handle() {
    let temporary: soroban_sdk::storage::Temporary = Env.storage().temporary();
    assert_eq!(std::mem::size_of_val(&temporary), 0);
}

#[test]
fn temporary_remains_empty_for_a_representative_key() {
    let temporary = Env.storage().temporary();
    assert_eq!(temporary.get::<u32, u32>(&7), None);
    assert!(!temporary.has(&7u32));

    temporary.set(&7u32, &42u32);
    assert_eq!(temporary.get::<u32, u32>(&7), None);
    assert!(!temporary.has(&7u32));
}
