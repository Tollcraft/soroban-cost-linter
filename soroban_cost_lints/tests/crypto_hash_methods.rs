//! Pins which hash methods `CRYPTO_HASH_METHODS` covers, and why the set is what
//! it is. Closes #1111.
//!
//! The lint passes match a method name against that table and then require the
//! receiver to be `soroban_sdk::crypto::Crypto`, so the table can only ever be
//! as long as the hash methods that type exposes. Two things were checked before
//! this file was written, and each is the reason for one test below:
//!
//! 1. `impl Crypto` in `soroban-sdk/src/crypto.rs` defines `env`, `sha256`,
//!    `keccak256`, `ed25519_verify`, `secp256k1_recover`, `secp256r1_verify`,
//!    `bls12_381` and `bn254` at v22.0.6, v26.0.0 and `main` — `sha256` and
//!    `keccak256` are the only byte-hash methods. `blake2b`, `blake2b_256`,
//!    `blake3`, `ripemd160` and `sha3_256` are not among them, so a contract
//!    cannot call them on `env.crypto()` and the lint has nothing to flag.
//! 2. `soroban-env-common/env.json` (the metered host interface the SDK wraps)
//!    lists `compute_hash_sha256` and `compute_hash_keccak256` in the `crypto`
//!    module and no function whose name contains `blake` on `main`, so the
//!    absence is not an SDK convenience layer hiding a host function.
//!
//! The `CryptoHazmat` primitives (`poseidon_permutation`,
//! `poseidon2_permutation`, `secp256k1_recover`, `ed25519_verify`) live on a
//! different receiver type and take structured, multi-argument input, which
//! `docs/lints/crypto_hash_of_constant.md` records under "Deliberately not
//! covered". They are asserted absent here so that widening this table stays a
//! deliberate act with a written reason, rather than a name someone expected to
//! find.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

/// The one recognised hash method per SDK name, with the host function that
/// makes it metered. A name in the table that is missing here fails the test:
/// the table is only allowed to contain methods whose cost basis is recorded.
const SDK_CRYPTO_HASH_METHODS: [(&str, &str); 2] = [
    ("sha256", "compute_hash_sha256"),
    ("keccak256", "compute_hash_keccak256"),
];

/// Names a reader might expect in a hash table and that `Crypto` does not
/// expose. Each is asserted absent, with the reason in the test output.
const NOT_SOROBAN_CRYPTO_HASH_METHODS: [&str; 7] = [
    "blake2b",
    "blake2b_256",
    "blake3",
    "ripemd160",
    "sha3_256",
    "sha1",
    "md5",
];

/// Methods on `soroban_sdk::crypto::CryptoHazmat`, not on `Crypto`. A receiver
/// type the passes never match, so adding one would make the lint silent about
/// it rather than broader.
const CRYPTO_HAZMAT_METHODS: [&str; 4] = [
    "poseidon_permutation",
    "poseidon2_permutation",
    "secp256k1_recover",
    "ed25519_verify",
];

fn workspace_dir() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path
}

fn lib_rs() -> String {
    let path = workspace_dir().join("soroban_cost_lints/src/lib.rs");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("Failed to read {}: {e}", path.display()))
}

/// Reads the string literals out of the `CRYPTO_HASH_METHODS` array.
fn recognised_methods() -> Vec<String> {
    let source = lib_rs();
    let marker = "const CRYPTO_HASH_METHODS: &[&str] = &[";
    let start = source
        .find(marker)
        .expect("CRYPTO_HASH_METHODS must be defined in soroban_cost_lints/src/lib.rs");
    let body = &source[start + marker.len()..];
    let end = body.find("];").expect("the table must be closed");
    body[..end]
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            entry
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
                .unwrap_or_else(|| panic!("each entry must be a quoted method name, got {entry}"))
                .to_owned()
        })
        .collect()
}

#[test]
fn table_covers_every_hash_method_crypto_exposes() {
    let recognised = recognised_methods();
    let mut expected: Vec<String> = SDK_CRYPTO_HASH_METHODS
        .iter()
        .map(|(name, _host_fn)| (*name).to_owned())
        .collect();
    let mut sorted = recognised.clone();
    sorted.sort();
    expected.sort();
    assert_eq!(
        sorted, expected,
        "the table must list exactly the hash methods `soroban_sdk::crypto::Crypto` defines; \
         the SDK's `impl Crypto` has no other byte-hash method to flag"
    );
    assert_eq!(
        recognised.len(),
        BTreeSet::from_iter(recognised.iter()).len(),
        "a duplicated entry would make the table and the docs disagree about what is covered"
    );
}

#[test]
fn every_recognised_name_has_a_metered_host_function() {
    for name in recognised_methods() {
        assert!(
            SDK_CRYPTO_HASH_METHODS
                .iter()
                .any(|(sdk_name, _host_fn)| *sdk_name == name),
            "{name} is in CRYPTO_HASH_METHODS but has no recorded host function; \
             add its `crypto` module entry from soroban-env-common/env.json to \
             SDK_CRYPTO_HASH_METHODS in this file first"
        );
    }
}

#[test]
fn names_the_sdk_does_not_have_are_not_in_the_table() {
    let recognised = recognised_methods();
    for name in NOT_SOROBAN_CRYPTO_HASH_METHODS {
        assert!(
            !recognised.iter().any(|entry| entry == name),
            "{name} was added to CRYPTO_HASH_METHODS, but `impl Crypto` in \
             soroban-sdk/src/crypto.rs does not define it at v22.0.6, v26.0.0 or main, and \
             the `crypto` module of soroban-env-common/env.json has no host function for it"
        );
    }
}

#[test]
fn hazmat_primitives_stay_out_of_the_hash_table() {
    let recognised = recognised_methods();
    for name in CRYPTO_HAZMAT_METHODS {
        assert!(
            !recognised.iter().any(|entry| entry == name),
            "{name} belongs to `CryptoHazmat`, which neither pass matches as a receiver; \
             `docs/lints/crypto_hash_of_constant.md` lists it under \"Deliberately not covered\""
        );
    }
}

/// Both passes read one table, so a method added for one lint cannot silently
/// skip the other, and a per-lint copy cannot drift.
#[test]
fn both_crypto_hash_passes_share_the_one_table() {
    let source = lib_rs();
    let definitions = source.matches("const CRYPTO_HASH_METHODS").count();
    assert_eq!(
        definitions, 1,
        "the table is defined {definitions} times in lib.rs; one definition feeds both passes"
    );

    let crate_dir = workspace_dir().join("soroban_cost_lints/src");
    let mut readers = 0;
    let mut hardcoded = Vec::new();
    for entry in fs::read_dir(&crate_dir).expect("src directory must be readable") {
        let path = entry.expect("readable src entry").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("src file must be readable");
        if text.contains("CRYPTO_HASH_METHODS") {
            readers += 1;
        }
        // A second, inlined list of hash names is the drift this guards.
        if path.file_name().and_then(|n| n.to_str()) != Some("lib.rs")
            && text.contains("\"sha256\"")
        {
            hardcoded.push(path);
        }
    }
    assert_eq!(
        readers, 2,
        "expected lib.rs and crypto_hash_of_loop_invariant.rs to read the table"
    );
    assert!(
        hardcoded.is_empty(),
        "these files hardcode a hash-method list instead of importing the table: {hardcoded:?}"
    );
}

/// Both passes decide "is this argument constant?" with the same helper, so the
/// runtime-argument exemption cannot differ per hash method: adding a method to the
/// table inherits the same treatment of dynamic arguments.
#[test]
fn constness_is_decided_by_one_shared_helper() {
    let loop_pass = workspace_dir().join("soroban_cost_lints/src/crypto_hash_of_loop_invariant.rs");
    let loop_source = fs::read_to_string(&loop_pass)
        .unwrap_or_else(|e| panic!("Failed to read {}: {e}", loop_pass.display()));
    assert!(
        loop_source.contains("is_const_expr(arg)"),
        "the loop-invariant pass no longer uses the shared is_const_expr helper, so a method \
         added to the table could treat runtime arguments differently here than in the constant pass"
    );
    assert!(
        lib_rs().contains("is_const_expr(arg)"),
        "the hash-of-constant pass no longer uses the shared is_const_expr helper"
    );
    let helper_defs = lib_rs().matches("fn is_const_expr<").count();
    assert_eq!(
        helper_defs, 1,
        "is_const_expr is defined {helper_defs} times; one definition has to serve both passes"
    );
}

#[test]
fn docs_name_every_recognised_method() {
    let recognised = recognised_methods();
    let docs_dir = workspace_dir().join("docs/lints");
    for page in [
        "crypto_hash_of_constant.md",
        "crypto_hash_of_loop_invariant.md",
    ] {
        let path = docs_dir.join(page);
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("Failed to read {}: {e}", path.display()));
        let what_it_does = text
            .split("## What it does")
            .nth(1)
            .and_then(|rest| rest.split("\n## ").next())
            .unwrap_or_else(|| panic!("{page} must have a \"What it does\" section"));
        for name in &recognised {
            assert!(
                what_it_does.contains(name),
                "{page} describes the lint without naming {name}, which the table recognises"
            );
        }
    }
}
