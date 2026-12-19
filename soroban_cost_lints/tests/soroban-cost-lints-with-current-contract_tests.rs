//! Exercise the actual SDK mock without moving the UI diagnostic spans.

// The imported lint examples intentionally contain unused bindings and a
// single-pass loop. Keep their original source layout for the golden files.
#[rustfmt::skip]
#[allow(dead_code, unused_variables)]
#[expect(clippy::empty_line_after_outer_attr, clippy::never_loop)]
#[path = "../ui/main.rs"]
mod fixture;

use fixture::soroban_sdk::deploy::Deployer;

#[test]
fn with_current_contract_accepts_zero_salt() {
    let Deployer = Deployer.with_current_contract([0; 32]);
}

#[test]
fn with_current_contract_accepts_distinct_salt_bytes() {
    let salt = std::array::from_fn(|i| i as u8 + 1);
    let target = Deployer.with_current_contract(salt);
    let Deployer = target;
    assert_eq!(target.uploaded_wasm_hash(), [0; 32]);
}
