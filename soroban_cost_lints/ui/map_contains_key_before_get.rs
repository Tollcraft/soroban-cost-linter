// UI fixture for `map_contains_key_before_get`.

pub mod soroban_sdk {
    pub struct Map;
    impl Map {
        pub fn new() -> Map {
            Map
        }
        pub fn contains_key<K>(&self, _k: &K) -> bool {
            false
        }
        pub fn get<K, V>(&self, _k: &K) -> Option<V> {
            None
        }
    }
}

use soroban_sdk::Map;

mod local {
    pub struct Map;
    impl Map {
        pub fn contains_key<K>(&self, _k: &K) -> bool {
            false
        }
        pub fn get<K, V>(&self, _k: &K) -> Option<V> {
            None
        }
    }
}

// Should Warn: the probe repeats the lookup that get() performs anyway.
fn bad_probe_then_get(map: &Map, key: u32) {
    let _present = map.contains_key(&key);
    let _value: Option<u32> = map.get(&key);
}

// Should Warn: a second map is matched by receiver identity, not by name.
fn bad_second_map(map_a: &Map, map_b: &Map, key: u32) {
    let _ = map_a;
    let _present = map_b.contains_key(&key);
    let _value: Option<u32> = map_b.get(&key);
}

// Near-miss: a probe with no following get is fine.
fn good_lone_probe(map: &Map, key: u32) -> bool {
    map.contains_key(&key)
}

// Near-miss: a different key means two distinct lookups.
fn good_different_key(map: &Map, key: u32) {
    let _present = map.contains_key(&key);
    let _value: Option<u32> = map.get(&(key + 1));
}

// Near-miss: the get is on a different map instance.
fn good_different_map(map_a: &Map, map_b: &Map, key: u32) {
    let _present = map_a.contains_key(&key);
    let _value: Option<u32> = map_b.get(&key);
}

// Near-miss: a same-named local type is not an SDK Map.
fn good_local_map(map: &local::Map, key: u32) {
    let _present = map.contains_key(&key);
    let _value: Option<u32> = map.get(&key);
}

// Near-miss: the lint can be suppressed per function.
#[allow(map_contains_key_before_get)]
fn good_allowed(map: &Map, key: u32) {
    let _present = map.contains_key(&key);
    let _value: Option<u32> = map.get(&key);
}

fn main() {}
