//! Exercise the actual UI mocks without changing diagnostic line numbers.
//! Env and Address are unit structs, so their no-argument methods have only
//! one input. The companion cases exercise the returned values in context.

// The standalone fixture intentionally contains unused examples and a
// single-pass loop. Preserve its formatting and diagnostic line numbers.
#[rustfmt::skip]
#[allow(dead_code, unused_variables)]
#[expect(clippy::empty_line_after_outer_attr, clippy::never_loop)]
#[path = "../ui/main.rs"]
mod fixture;

use fixture::soroban_sdk::{Address, Env, deploy::Deployer};

#[test]
fn deployer_returns_empty_facade() {
    let Deployer = Env.deployer();
}

#[test]
fn deployer_selects_current_contract_with_nonzero_salt() {
    let target = Env.deployer().with_current_contract([7; 32]);
    assert_eq!(target.uploaded_wasm_hash(), [0; 32]);
}

#[test]
fn current_contract_address_returns_empty_address() {
    let Address = Env.current_contract_address();
}

#[test]
fn current_contract_address_accepts_auth_arguments() {
    let env = Env;
    env.current_contract_address().require_auth_for_args(&[env]);
}

#[test]
fn require_auth_accepts_plain_address() {
    let () = Address.require_auth();
}

#[test]
fn require_auth_accepts_repeated_contract_checks() {
    let address = Env.current_contract_address();
    address.require_auth();
    address.require_auth();
}

#[test]
fn require_auth_for_args_accepts_empty_slice() {
    let () = Address.require_auth_for_args(&[]);
}

#[test]
fn require_auth_for_args_accepts_multiple_environments() {
    Address.require_auth_for_args(&[Env, Env]);
}
