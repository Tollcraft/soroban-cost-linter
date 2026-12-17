# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to Semantic Versioning.

## [Unreleased]

### Fixed

- `unbounded_recursion` no longer reports a recursive cycle whose call sites live in test code (`#[test]` functions or anything under `#[cfg(test)]`), matching the exemption `formatted_panic_payload` already makes.
- `string_concat_in_loop` now sees a byte buffer grow through a path call such as `Vec::append(&mut bytes, &mut piece)`, `Vec::push(&mut bytes, b)` or `<Vec<u8> as Extend<u8>>::extend(&mut bytes, ..)`, matching the method-call form, and treats `Vec::clear(&mut bytes)` as a reset like `bytes.clear()`.
- `unwrap_on_storage_get` now also flags the UFCS spelling `Instance::get(&storage, &key).unwrap()`, matching the method-call form.
- `unbounded_input_loop` now identifies caller-sized collections by exact Soroban
  definition path (`soroban_sdk::vec::Vec`, `soroban_sdk::map::Map`,
  `soroban_sdk::bytes::Bytes`) instead of scanning the rendered type name for
  `Vec`/`Map`/`Array`/`Bytes`/`Set`. A `std::collections::HashMap<u32, u32>` loop
  whose body writes to storage is no longer reported as caller-driven input, and
  the report can be suppressed per collection again.
- `require_auth_in_loop` now detects repeated authorization calls inside iterator closures, including `require_auth_for_args`.
- `generate-lint-docs` now rejects unknown flags (such as a mistyped `--chek`) and a `--workspace-root` with no value, exiting non-zero instead of rewriting the docs or falling back to the current directory.
- `cargo-cost-lint --config <DIR>` now errors when the path is a directory instead of silently ignoring it.
- `cargo-cost-lint --clear-cache --quiet` no longer prints the success line.
- `validate-toolchain-pins.sh` now exits 1 when a guarded file carries no nightly pin, or is missing altogether, instead of warning and passing. When `api.github.com` cannot be consulted it warns, skips the `clippy_utils` date check and still passes, instead of comparing against a date it invented; the skip path used to abort with exit 1 and no error to explain it.
- `validate-toolchain-pins.sh` now reads the `clippy_utils` commit date through its `sed` fallback when neither `jq` nor `python3` is installed. The fallback required GitHub's pretty-printed `"committer": {` spacing and matched a line range, so on a machine with no JSON interpreter it could not parse single-line JSON responses and reported a valid pin as `Invalid or unreachable clippy_utils rev`.
- `DEVELOPING_LINTS.md` section 5 now lists `bash .github/scripts/validate-toolchain-pins.sh` alongside the other four checks, so the guide a lint author follows matches the steps in `.github/workflows/lint.yml` and `CONTRIBUTING.md` instead of leaving the toolchain-pin guard to fail only in CI.

### Added

- New lint `vec_index_in_loop` detecting a `for` loop that reads a `soroban_sdk::Vec` through `get`/`get_unchecked` with its own loop variable, which pays one metered host call per element.
- New lint `host_container_construction_in_loop` detecting `Vec::new`, `Map::new` and `Bytes::new` calls on Soroban SDK containers inside loops.
- New lint `map_contains_key_before_get` detecting a `contains_key` probe immediately followed by a `get` of the same key on the same Soroban `Map`.
- New lint `storage_has_before_get` detecting a storage `has()` probe in an `if` condition or `match` guard that guards a `get()` of the same accessor and key.
- New lint `storage_read_after_write_same_key` detecting the first `get` of a storage key after that key was written in the same function body.
- New lint `bytes_comparison_via_allocvec` detecting `==`/`!=` on two `Bytes::to_allocvec()` conversions, which copies both host values into guest memory for one comparison.
- New lint `formatted_assert_payload` detecting `assert!`, `debug_assert!`, `assert_eq!` and `assert_ne!` calls with formatted failure messages, which pull `core::fmt` into the contract.
- New lint `string_from_str_in_loop` detecting repeated `String::from_str` calls on a literal or `const` inside loops.
- New lint `vec_remove_front_in_loop` detecting `Vec::remove(0)` inside loops, whose repeated element shifts make a drain quadratic.
- New lints `address_equality_via_to_string`, `address_from_string_in_loop`, `bytes_indexed_read_in_loop` and `sort_in_loop` for avoiding allocated Address string comparisons, repeated strkey parsing, per-byte Bytes host reads and sorting Soroban Vec values inside loops.
- New lint `collection_len_from_storage` detecting a stored `Vec`/`Map`/`Bytes` read with `get` that is immediately unwrapped and used only for `len()` or `is_empty()`, where `has` or a stored counter avoids decoding the whole collection.
- New lint `crypto_hash_of_loop_invariant` detecting `sha256`/`keccak256` calls on `env.crypto()` inside a loop whose argument is a loop-invariant local, so the digest can be computed once before the loop.
- New lint `string_type_as_storage_key` detecting `get`/`has`/`set` calls whose key is a `String::from_str` of a short literal, suggesting `symbol_short!` or a fixed-width integer key.
- New lint `symbol_to_string_in_loop` detecting `Symbol::to_string()` calls inside `for`, `while` and `loop` bodies, where comparing symbols directly or hoisting the conversion avoids a host allocation per iteration.
- New lint `collection_len_in_loop_condition` detecting `.len()` calls on Soroban `Vec`/`Map` in a `while` loop condition when the collection is not mutated inside the loop, where the length is re-fetched through a metered host call on every iteration.
- New lint `symbol_new_for_short_literal` detecting `Symbol::new(&env, "literal")` calls where the literal is a valid short symbol (≤ 9 chars, alphanumeric + underscore) and suggesting the `symbol_short!` macro for compile-time creation.
- New lint `bytes_append_in_loop` flagging growth-method calls (`append`, `push_back`, `insert`, `extend_from_array`) on Soroban SDK containers (`Bytes`, `Vec`, `Map`) inside loop bodies.
- New lint `require_auth_in_loop` detecting `Address::require_auth` and `Address::require_auth_for_args` calls inside loop bodies (`for`, `while`, `loop`) and suggesting that distinct addresses be authorized once before the loop.
- New lint `redundant_require_auth` detecting duplicate `Address::require_auth` / `Address::require_auth_for_args` calls on the same address within a single function body without an intervening cross-contract call. Authorization context resets across `env.invoke_contract` and `env.try_invoke_contract` boundaries.
- New lint `storage_write_without_read` detecting storage `.set()` calls where the same key is never subsequently read, flagging wasteful storage writes that drive up Soroban fees.
- New lint `float_arithmetic_in_contract` detecting floating-point arithmetic (`f32`/`f64`) in contract code, where fixed-point integer arithmetic is preferred for both cost efficiency and consensus determinism.
- New lint `duplicate_storage_key_construction` detecting when the same storage key expression is constructed in two or more distinct function bodies, suggesting hoisting to a `const` or key enum to reduce host calls and prevent silent key typos.
- New lint `inefficient_bytes_concat` detecting repeated `Bytes` concatenation using `+` inside loops, which creates unnecessary per-iteration allocations.
- New lint `map_insert_in_loop` detecting `Map::insert()` calls inside loop bodies.
- New lint `signature_verification_in_loop` detecting `env.crypto().ed25519_verify()`/`secp256k1_recover()`/`secp256r1_verify()` calls inside loop bodies, suggesting batch/aggregate signature verification or a bulk callee entrypoint instead.
- New lint `instance_storage_for_unbounded_data` detecting `env.storage().instance().set(...)` calls where the written value is an unbounded `Vec`/`Map`/`Bytes`, since instance storage is re-read and rewritten as a single blob on every contract invocation regardless of which call touches it.
- New lint `formatted_panic_payload` detecting `format!(...)`, `panic!(...)` with formatting arguments, and `.expect(&format!(...))`, all of which pull `core::fmt` string-formatting machinery into a `#![no_std]` contract; the diagnostic points at `panic_with_error!` with a `#[contracterror]` enum as the cheap alternative. Skips `#[cfg(test)]` code.
- Integration test `documented_formats_are_accepted` asserting every `--format` value documented in the README (`text`, `json`, `sarif`, `github`) is accepted by the CLI, with a negative control to prevent future docs/CLI drift.
- New lint `loop_invariant_storage_access` detecting storage operations inside loops whose operands are provably loop-invariant, so the access can be hoisted out of the loop.
- New lint `soroban_redundant_storage_read` detecting multiple sequential reads of the same storage key without an intervening modification.
- New lint `soroban_inefficient_bytes_concat` detecting inefficient `Bytes` concatenation inside loop bodies.
- New lint `host_in_loop` detecting use of a `Host` object inside a loop.
- New lint `contract_call_in_loop` detecting cross-contract invocation inside loop bodies, where each call pays VM instantiation and dispatch overhead.
- New lint `unbounded_input_loop` detecting loop bounds derived from untrusted input with a storage write in the body, flagging caller-controlled storage write amplification.
- New lint `storage_key_construction_in_loop` detecting storage keys constructed inside a loop body where they could be hoisted.
- New lint `vec_where_slice_could_be_used` detecting `soroban_sdk::Vec` passed by value where a native Rust slice would suffice.
- New lint `extend_ttl_in_loop` detecting `extend_ttl` calls inside loop bodies, which pay a metered host call and rent per iteration.
- New lint `linear_scan_in_loop` detecting linear scans over collections inside loops, which turn O(n) work into O(n²).
- New lint `persistent_read_without_ttl_extension` detecting reads of persistent storage without a TTL extension, avoiding the archival cost cliff.
- New lint `unnecessary_string_to_bytes` detecting unnecessary `String` to `Bytes` conversions.
- New lint `unbounded_recursion` detecting direct and mutual recursion whose depth is driven by caller-supplied input (e.g. recursion over a caller-supplied `Vec`/`&[T]` length), reporting the full call cycle (`process -> process_child -> process`).
- New lint `cross_contract_result_discarded` detecting `Env::invoke_contract` calls whose non-unit return value is discarded (bound to `_` or dropped as a bare statement), since a cross-contract invocation pays for a full host dispatch, metered execution, and the return value's conversion back across the boundary.
- New lint `storage_read_never_written` detecting storage reads of a key that is never written by a statically-known `set`/`has` anywhere else in the crate. It accumulates reads and writes across the whole crate and reports only at the end of the crate, firing at the read site. Defaults to `warn` (not `deny`) because it is heuristic: the write may live in another contract (cross-contract state sharing), or the key may be constructed dynamically. Dynamic keys neither fire nor suppress findings about unrelated static keys.
- Expanded `loop_invariant_storage_access` test coverage from 2 to 11 cases, pinning down the paths the loop-dependence analysis can take: a loop-bound receiver, a loop-mutated key, a per-iteration `let` key, a hoisted key, a `while` loop, a non-terminal method (`extend_ttl`), a closure body, a nested loop, and `#[allow]` suppression. The new cases also pin the per-call granularity: when only an argument is loop-varying, the argument-bearing call is exempt while the invariant receiver chain (`env.storage()`, `.instance()`) is still reported.
- Expanded the `require_auth_in_loop`, `storage_write_without_read`, `redundant_require_auth` and `soroban_redundant_storage_read` fixtures, and added unit tests for the extracted passes (method tables, storage-accessor paths, and the read/write pairing analysis) so the reachable branches are pinned before the modules are refactored.
- New lint `val_conversion_chain` flagging values shuttled through `Val` three or more times across a binding chain (`into_val` / `try_into_val` / `from_val` / `try_from_val`), where converting directly to the final representation would cross the host boundary once instead of once per hop.
- New lint `storage_read_modify_write` flagging storage keys that complete two or more full read-modify-write cycles (`get` then `set`) within one function body, reported from the second cycle onward, since the value never left the host between cycles and the repeat read and write buy nothing.
- New UI fixtures `unbounded_input_loop_map_keys`, `unbounded_input_loop_remove`, `unbounded_input_loop_std_hashmap` and `string_concat_in_loop_single_report`, pinning `Map::keys()`/`values()`/`iter()` as caller-driven iteration, `remove` as a metered write, `std` `HashMap`/`HashSet`/`BTreeMap`/`Vec` loops staying silent while the Soroban `Vec`/`Map`/`Bytes` pairs still report, and exactly one `string_concat_in_loop` diagnostic per `String::from_bytes` expression.
- New test suite `soroban_cost_lints/tests/crypto_hash_methods.rs` pinning `CRYPTO_HASH_METHODS` to the hash methods `soroban_sdk::crypto::Crypto` really exposes (`sha256`, `keccak256`), pinning that both crypto passes read that one table and decide constness through the shared `is_const_expr`, and pinning that both lint pages name every recognised method. Names the SDK does not have (`blake2b_256`, `blake3`, `ripemd160`, `sha3_256`) and the `CryptoHazmat` primitives are asserted absent, so widening the table stays a deliberate change with a recorded host function.
- New `.github/scripts/tests/validate_pins_minimal_env.sh`, which runs the pin guard under `env -i` with a PATH that hides `jq`, `python3` and `curl`, and feeds it the compact placeholder, a pretty-printed API body and a single-line body, with an author date far from the nightly so a parser that reads the wrong object cannot pass.
- New `.github/scripts/tests/developing_lints_parity.sh`, which derives the required pre-pull-request command list from `.github/workflows/lint.yml`, `CONTRIBUTING.md` and the `Makefile` and asserts `DEVELOPING_LINTS.md` section 5 lists exactly that set.

### Changed

- `soroban_cost_lints` internal layout: the `require_auth_in_loop`,
  `storage_write_without_read`, `redundant_require_auth` and
  `soroban_redundant_storage_read` lint passes moved out of `src/lib.rs` into
  their own modules, matching the lints already organised that way. Detection
  behaviour, messages, help text and diagnostic ordering are unchanged — apart
  from `soroban_redundant_storage_read`, whose storage-accessor test now uses a
  cached def-path string comparison instead of three `match_soroban_def_path`
  walks per call, so it allocates no intermediate path strings.
- `soroban_cost_lints` internal layout: the `unwrap_on_storage_get`,
  `loop_invariant_storage_access` and `string_concat_in_loop` lint passes moved
  out of `src/lib.rs` into their own modules, matching the six lints already
  organised that way. Lint names, levels, messages, help text, detection
  behaviour and diagnostic ordering are unchanged — the golden `ui/*.stderr`
  files and the corpus baseline are byte-identical.
- Removed a dead second `unbounded_input_loop` implementation that was left in
  `src/lib.rs` (a `check_fn`-based pass with its own `ParamHirIdCollector` and
  `UnboundedLoopWalker`); only the `src/unbounded_input_loop.rs` pass is
  registered, so the duplicate was never run.
- `unbounded_input_loop` now reuses the loop body that the `for`-loop match
  already yields instead of desugaring the loop a second time to recover it,
  and dropped a redundant `ends_with` scan in its collection type test
  (a `contains` hit already implies the suffix match).
- `cargo-cost-lint` can now be packaged and published: `build.rs` falls back to a bundled snapshot in `cargo-cost-lint/lint-data/` when built outside the workspace, `publish = false` is removed, and the manifest has a `description`. Refresh the snapshot with `make sync-lint-data`; a test fails when it drifts.
- `unnecessary_host_function_call` now covers every host accessor reachable from
  `Env` — `crypto()`, `prng()`, `events()`, `deployer()` and
  `current_contract_address()` alongside `ledger()` — and no longer reports
  calls whose receiver or arguments change from iteration to iteration.
- `unnecessary_host_function_call` now also fires for host function calls inside
  iterator closures (`.iter().for_each(...)` and other multi-call closures),
  matching the behaviour inside `for` / `while` / `loop`.
- `soroban_storage_in_loop` differentiates the help text for storage reads
  versus writes inside loops. Reads (`.get` / `.has`) now suggest hoisting a
  loop-invariant read or batching; writes (`.set`) keep the accumulate-and-flush
  advice.
- `soroban_storage_in_loop` now collapses overlapping warnings on a chained
  expression like `env.storage().instance().set(&k, &v)` into a single warning
  keyed on the terminal `.get` / `.has` / `.set`. Intermediate accessor calls
  no longer contribute separate diagnostics.
- Documented the `--config <PATH>` flag of `cargo cost-lint` in `README.md` and
  `docs/integration.md`. A `budget.toml` in the directory the tool is run from
  is picked up automatically; `--config <PATH>` points it at a config
  elsewhere. The tool does not walk up to a workspace-root `budget.toml`; when
  no config is found, every lint runs at its declared default level.
- Split the `soroban_storage_in_loop` lint page into a `Writes (set)` and
  `Reads (get, has)` section, each with its own suggested-fix hint that lines
  up with the diagnostic help text.
- Added `docs/lint_categories.md` documenting the five `LintCategory` values
  (`StorageOperations`, `Compute`, `Memory`, `EntryLifecycle`,
  `SymbolOperations`), the metered Soroban resource each maps to, and how to
  pick a category for a new lint. The contributing and lint-authoring guides
  now link to it instead of carrying an incomplete inline list.

### Fixed

- `DEVELOPING_LINTS.md` named `dylint_lint_impl!` as the registration point that
  loads a lint pass. It is not: the crate-local macro only expands to
  `impl_lint_pass!(SorobanCostLints => [ ... ])`, and the pass is loaded by the
  `lint_store.register_late_pass(...)` call inside `register_lints`. The guide
  now names every real registration point, explains what `dylint_lint_impl!`
  does (and that omitting a lint from it does not stop that lint's pass from
  firing), and documents the build-time cross-check that keeps the
  `dylint_lint_impl!` list, the `register_lints` list and `LINT_METADATA` in
  step.
- `docs/SUMMARY.md` listed twelve of the thirty-five shipped lints, so the
  other twenty-three lint pages were unreachable from the docs sidebar. The
  "Lints" chapter now carries one entry per registered lint, in the order
  `docs/lint_catalog.md` uses, and
  `cargo run -p generate-lint-docs -- --check` fails when the summary drifts
  from the registered set, links a lint twice, or links a page that does not
  exist.
- `README.md` and `CONTRIBUTING.md` described the linter as hooking into the
  Rust compiler's AST. The shipped passes are HIR consumers; only
  `formatted_panic_payload` needs an early AST pass, for the `format_args!`
  nodes the HIR no longer exposes.
- `CONTRIBUTING.md` told contributors to regenerate `docs/lints/lint-registry.json`,
  a file the generator never writes. It now names the two files the generator
  does write, `docs/lints/README.md` and `docs/lint_catalog.md`.
- `cargo-cost-lint`'s `build.rs` read `LINT_METADATA` with the pre-refactor
  `LintMetadata { lint: .. }` shape, so the registry never matched and every
  lint's `category` silently came out as `Unknown` in `--list-lints`. The build
  script now parses `LintMeta { name: .. }`, cross-checks the registration
  lists, the `declare_lint!` blocks and `LINT_METADATA` against each other, and
  fails the build on any mismatch instead of emitting a partial inventory.
  `unnecessary_host_function_call_legacy`, which had no `LINT_METADATA` row, is
  now registered under `Host`.
- `cargo-cost-lint --verbose` reported the config twice (`Using config file:` /
  `No budget.toml found,` plus the `[verbose] config:` line). The `[verbose]
  config:` line is now the only verbose form; default-verbosity `Using config:`
  and `Warning: budget.toml not found` are unchanged and, like `--quiet`, now
  pinned by `cargo-cost-lint/tests/cli_config_notices.rs`.
- `cargo-cost-lint --verbose` printed `DYLINT_RUSTFLAGS: (empty)` when no lint
  flags were added, although `cargo dylint` still inherited the caller's
  `DYLINT_RUSTFLAGS`. The verbose line now shows the inherited value, with the
  tool's flags appended after it.
- `--diff-only` was ignored in the default text output when no `.lintignore`
  was present: findings in unchanged files were still printed. Text-mode
  `--diff-only` runs now go through the same per-finding filter as the
  `json`, `github` and `sarif` formats.

## [0.1.1]

### Changed

- Updated the workspace crate versions to `0.1.1` in preparation for the release.

## [0.1.0]

### Added

- Three built-in Soroban cost lints.
- `cargo-cost-lint` CLI wrapper.
- Support for configuring lint levels using `budget.toml`.
