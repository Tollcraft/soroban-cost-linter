// UI fixture for `storage_read_after_write_same_key`.
#![allow(
    soroban_redundant_storage_read,
    discarded_storage_read,
    storage_write_without_read,
    storage_read_modify_write,
    storage_write_of_unchanged_value,
    repeated_instance_write_same_key,
    persistent_read_without_ttl_extension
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
            pub fn get<K, V>(&self, _k: &K) -> Option<V> {
                None
            }
            pub fn set<K, V>(&self, _k: &K, _v: &V) {}
        }

        pub struct Persistent;
        impl Persistent {
            pub fn get<K, V>(&self, _k: &K) -> Option<V> {
                None
            }
            pub fn set<K, V>(&self, _k: &K, _v: &V) {}
        }
    }
}

use soroban_sdk::Env;

// Should Warn: the read re-decodes the value just written.
fn bad_write_then_read(env: &Env, key: u32, value: u32) {
    let storage = env.storage().instance();
    storage.set(&key, &value);
    let _again: Option<u32> = storage.get(&key);
}

// Should Warn: the ordered walk follows the read into a nested if block.
fn bad_nested_if_after_write(env: &Env, key: u32, value: u32, condition: bool) {
    let storage = env.storage().instance();
    storage.set(&key, &value);
    if condition {
        let _again: Option<u32> = storage.get(&key);
    }
}

// Should Warn: only the first read after the write is reported here.
fn bad_only_first_read(env: &Env, key: u32, value: u32) {
    let storage = env.storage().persistent();
    storage.set(&key, &value);
    let _first: Option<u32> = storage.get(&key);
    let _second: Option<u32> = storage.get(&key);
}

// Near-miss: a plain read without a preceding write is fine.
fn good_read_only(env: &Env, key: u32) {
    let storage = env.storage().instance();
    let _value: Option<u32> = storage.get(&key);
}

// Near-miss: the read targets a different key.
fn good_different_key(env: &Env, key: u32, value: u32) {
    let storage = env.storage().instance();
    storage.set(&key, &value);
    let _other: Option<u32> = storage.get(&(key + 1));
}

// Near-miss: the write and read use different accessors.
fn good_different_accessor(env: &Env, key: u32, value: u32) {
    let instance = env.storage().instance();
    let persistent = env.storage().persistent();
    instance.set(&key, &value);
    let _other: Option<u32> = persistent.get(&key);
}

// Near-miss: two writes before the read are another lint's territory.
fn good_second_set_suppresses(env: &Env, key: u32, value: u32) {
    let storage = env.storage().instance();
    storage.set(&key, &value);
    storage.set(&key, &(value + 1));
    let _again: Option<u32> = storage.get(&key);
}

// Near-miss: the lint can be suppressed per function.
#[allow(storage_read_after_write_same_key)]
fn good_allowed(env: &Env, key: u32, value: u32) {
    let storage = env.storage().instance();
    storage.set(&key, &value);
    let _again: Option<u32> = storage.get(&key);
}

fn main() {}
