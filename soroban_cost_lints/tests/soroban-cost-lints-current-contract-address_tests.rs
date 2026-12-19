//! Boundary pins for the `Env::current_contract_address` fixture stub
//! (`soroban_cost_lints/ui/contract_call_in_loop.rs`), issue #1203.
//!
//! `current_contract_address` takes no arguments and returns the fixture's
//! zero-sized `Address` value. The boundary case calls it directly on a fresh
//! `Env`; the representative case calls it through a cloned `Env`, which is the
//! other receiver shape the fixture exposes.

#![allow(unknown_lints, dead_code)]

#[rustfmt::skip]
#[path = "../ui/contract_call_in_loop.rs"]
mod contract_call_in_loop;

pub use contract_call_in_loop::soroban_env_host;

use contract_call_in_loop::soroban_sdk::{Address, Env};

#[test]
fn current_contract_address_boundary_without_arguments_returns_zero_value() {
    let env = Env;
    let address: Address = env.current_contract_address();
    assert_eq!(
        std::mem::size_of_val(&address),
        0,
        "the fixture's Address stub must stay a zero-sized value"
    );
}

#[test]
fn current_contract_address_representative_receiver_returns_zero_value() {
    let env = Env;
    let cloned = env.clone();
    let address: Address = cloned.current_contract_address();
    assert_eq!(
        std::mem::size_of_val(&address),
        0,
        "the fixture's Address stub must stay a zero-sized value on a cloned Env"
    );
}
