// UI fixture for `storage_has_before_get`.
#![allow(
    soroban_redundant_storage_read,
    discarded_storage_read,
    storage_write_without_read,
    storage_read_modify_write,
    persistent_read_without_ttl_extension,
    storage_read_after_write_same_key
)]

pub mod soroban_sdk {
    pub struct Env;
    impl Env {
        pub fn storage(&self) -> storage::Storage {
            storage::Storage
        }
    }

    pub mod storage {
        pub struct Storage;
        impl Storage {
            pub fn instance(&self) -> Instance {
                Instance
            }
            pub fn persistent(&self) -> Persistent {
                Persistent
            }
        }

        pub struct Instance;
        impl Instance {
            pub fn has<K>(&self, _k: &K) -> bool {
                false
            }
            pub fn get<K, V>(&self, _k: &K) -> Option<V> {
                None
            }
            pub fn set<K, V>(&self, _k: &K, _v: &V) {}
        }

        pub struct Persistent;
        impl Persistent {
            pub fn has<K>(&self, _k: &K) -> bool {
                false
            }
            pub fn get<K, V>(&self, _k: &K) -> Option<V> {
                None
            }
            pub fn set<K, V>(&self, _k: &K, _v: &V) {}
        }
    }
}

use soroban_sdk::Env;

// Should Warn: the probe is an if condition and the read is in its body.
fn bad_if_has_then_get(env: &Env, key: u32) {
    let storage = env.storage().instance();
    if storage.has(&key) {
        let _value: Option<u32> = storage.get(&key);
    }
}

// Should Warn: the same shape behind a match guard.
fn bad_match_guard_has_then_get(env: &Env, key: u32) {
    let storage = env.storage().instance();
    match key {
        _ if storage.has(&key) => {
            let _value: Option<u32> = storage.get(&key);
        }
        _ => {}
    }
}

// Near-miss: the statement-pair shape belongs to soroban_redundant_storage_read.
fn good_statement_pair(env: &Env, key: u32) {
    let storage = env.storage().instance();
    let _present = storage.has(&key);
    let _value: Option<u32> = storage.get(&key);
}

// Near-miss: the guarded block reads a different key.
fn good_different_key(env: &Env, key: u32) {
    let storage = env.storage().instance();
    if storage.has(&key) {
        let _value: Option<u32> = storage.get(&(key + 1));
    }
}

// Near-miss: the guarded block reads through a different accessor.
fn good_different_accessor(env: &Env, key: u32) {
    let instance = env.storage().instance();
    let persistent = env.storage().persistent();
    if instance.has(&key) {
        let _value: Option<u32> = persistent.get(&key);
    }
}

// Near-miss: a write of the same key between probe and read changes the value.
fn good_set_suppresses(env: &Env, key: u32) {
    let storage = env.storage().instance();
    if storage.has(&key) {
        storage.set(&key, &7u32);
        let _value: Option<u32> = storage.get(&key);
    }
}

// Near-miss: the lint can be suppressed per function.
#[allow(storage_has_before_get)]
fn good_allowed(env: &Env, key: u32) {
    let storage = env.storage().instance();
    if storage.has(&key) {
        let _value: Option<u32> = storage.get(&key);
    }
}

fn main() {}
