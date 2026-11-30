// UI fixture for `host_container_construction_in_loop`.

pub mod soroban_sdk {
    pub struct Bytes;
    impl Bytes {
        pub fn new() -> Bytes {
            Bytes
        }
        pub fn with_capacity(_n: u32) -> Bytes {
            Bytes
        }
    }

    pub struct Vec;
    impl Vec {
        pub fn new() -> Vec {
            Vec
        }
        pub fn with_capacity(_n: u32) -> Vec {
            Vec
        }
    }

    pub struct Map;
    impl Map {
        pub fn new() -> Map {
            Map
        }
        pub fn with_capacity(_n: u32) -> Map {
            Map
        }
    }
}

use soroban_sdk::{Bytes, Map, Vec};

mod local {
    pub struct Vec;
    impl Vec {
        pub fn new() -> Vec {
            Vec
        }
    }
}

// Should Warn: all three SDK constructors inside a for loop.
fn bad_for_loop() {
    for _ in 0..3 {
        let _bytes = Bytes::new();
        let _vec = Vec::new();
        let _map = Map::new();
    }
}

// Should Warn: constructors in a while loop.
fn bad_while_loop() {
    let mut i = 0;
    while i < 3 {
        let _vec = Vec::new();
        i += 1;
    }
}

// Should Warn: constructors in a loop loop.
fn bad_loop_loop() {
    let mut i = 0;
    loop {
        let _map = Map::new();
        i += 1;
        if i >= 3 {
            break;
        }
    }
}

// Near-miss: constructors outside a loop are ordinary allocations.
fn good_outside_loop() {
    let _vec = Vec::new();
    let _map = Map::new();
    let _bytes = Bytes::new();
}

// Near-miss: std Vec is not a Soroban host container.
fn good_std_vec_in_loop() {
    for _ in 0..3 {
        let _std_vec = std::vec::Vec::<u32>::new();
    }
}

// Near-miss: a same-named local type must not match by method text.
fn good_local_vec_in_loop() {
    for _ in 0..3 {
        let _local = local::Vec::new();
    }
}

// Near-miss: a different constructor on an SDK container is not flagged.
fn good_with_capacity_in_loop() {
    for _ in 0..3 {
        let _vec = Vec::with_capacity(4);
    }
}

// Near-miss: the lint can be suppressed per function.
#[allow(host_container_construction_in_loop)]
fn good_allowed() {
    for _ in 0..3 {
        let _vec = Vec::new();
    }
}

fn main() {}
