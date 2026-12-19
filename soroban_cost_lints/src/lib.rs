#![feature(rustc_private)]

extern crate rustc_ast;
extern crate rustc_data_structures;
extern crate rustc_errors;
extern crate rustc_hir;
extern crate rustc_lint;
extern crate rustc_middle;
extern crate rustc_session;
extern crate rustc_span;

use clippy_utils::diagnostics::{span_lint_and_help, span_lint_and_sugg};
use clippy_utils::get_enclosing_loop_or_multi_call_closure;
use clippy_utils::macros::{FormatArgsStorage, is_panic, root_macro_call_first_node};
use clippy_utils::res::MaybeDef;
use clippy_utils::res::MaybeResPath;
use clippy_utils::source::snippet_opt;
use clippy_utils::ty::peel_and_count_ty_refs;
use clippy_utils::usage::local_used_after_expr;
use clippy_utils::usage::mutated_variables;
use clippy_utils::{get_parent_expr, is_in_test};
use rustc_ast::LitKind;
use rustc_errors::Applicability;
use rustc_hir as hir;
use rustc_hir::def::DefKind;
use rustc_hir::intravisit::{self, FnKind, Visitor};
use rustc_hir::{HirId, HirIdSet};
use rustc_lint::{EarlyContext, EarlyLintPass, LateContext, LateLintPass, LintStore};
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::DesugaringKind;
use rustc_span::def_id::{DefId, LocalDefId};
use rustc_span::sym;
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;

mod address_equality_via_to_string;
mod address_from_string_in_loop;
mod auths_read_in_loop;
mod blind_storage_write;
mod bytes_comparison_via_allocvec;
mod bytes_indexed_read_in_loop;
mod bytes_slice_copy_in_loop;
mod collection_len_from_storage;
mod collection_len_in_loop_condition;
mod cross_contract_result_discarded;
mod crypto_hash_of_loop_invariant;
mod deploy_in_loop;
mod discarded_storage_read;
mod duplicate_storage_key_construction;
mod excessive_vec_capacity;
mod formatted_assert_payload;
mod hardcoded_network_id;
mod host_container_clone_in_loop;
mod host_container_construction_in_loop;
mod include_bytes_in_contract;
mod instance_storage_write_in_loop;
mod large_constant_array;
mod large_value_decoded_for_one_field;
mod ledger_context_read_in_loop;
mod loop_invariant_storage_access;
mod map_contains_key_before_get;
mod map_iter_then_lookup;
mod nested_loop_storage_access;
mod option_wrapping_in_storage;
mod persistent_storage_for_ephemeral_data;
mod persistent_write_without_ttl_extension;
mod redundant_address_clone;
mod redundant_require_auth;
mod redundant_val_conversion;
mod repeated_instance_write_same_key;
mod require_auth_in_loop;
mod soroban_redundant_storage_read;
mod sort_in_loop;
mod storage_has_before_get;
mod storage_read_after_write_same_key;
mod storage_read_modify_write;
mod storage_write_of_unchanged_value;
mod storage_write_without_read;
mod string_concat_in_loop;
mod string_from_str_in_loop;
mod string_type_as_storage_key;
mod symbol_to_string_in_loop;
mod token_transfer_in_loop;
mod unbounded_input_loop;
mod unwrap_on_storage_get;
mod val_conversion_chain;
mod vec_index_in_loop;
mod vec_remove_front_in_loop;

dylint_linting::dylint_library!();

/// Implements the aggregate lint pass for the lint list below.
///
/// `cargo-cost-lint`'s build.rs parses this invocation textually to derive the
/// lint inventory it documents, so the bracketed list is the single source of
/// truth for both the pass and the generated docs. Keeping the macro means the
/// list stays in the shape build.rs expects.
macro_rules! dylint_lint_impl {
    ($pass:ident, [$($lint:ident),* $(,)?]) => {
        rustc_session::impl_lint_pass!($pass => [$($lint),*]);
    };
}

/// Registers every lint that the Dylint driver should load, plus a `LateLintPass`
/// for each lint that has a concrete pass implementation.
#[unsafe(no_mangle)]
pub fn register_lints(sess: &rustc_session::Session, lint_store: &mut LintStore) {
    let _ = sess;
    lint_store.register_lints(&[
        SOROBAN_STORAGE_IN_LOOP,
        CRYPTO_HASH_OF_CONSTANT,
        HOST_IN_LOOP,
        STRING_CONCAT_IN_LOOP,
        REDUNDANT_ENV_CLONE,
        UNNECESSARY_HOST_FUNCTION_CALL,
        SOROBAN_REDUNDANT_STORAGE_READ,
        STORAGE_READ_MODIFY_WRITE,
        STORAGE_WRITE_WITHOUT_READ,
        DISCARDED_STORAGE_READ,
        INSTANCE_STORAGE_FOR_UNBOUNDED_DATA,
        PERSISTENT_READ_WITHOUT_TTL_EXTENSION,
        LOOP_INVARIANT_STORAGE_ACCESS,
        STORAGE_KEY_CONSTRUCTION_IN_LOOP,
        BYTES_APPEND_IN_LOOP,
        UNBOUNDED_INPUT_LOOP,
        UNNECESSARY_STRING_TO_BYTES,
        MAP_INSERT_IN_LOOP,
        INEFFICIENT_BYTES_CONCAT,
        CONTRACT_CALL_IN_LOOP,
        EXTEND_TTL_IN_LOOP,
        FORMATTED_PANIC_PAYLOAD,
        LINEAR_SCAN_IN_LOOP,
        REQUIRE_AUTH_IN_LOOP,
        SIGNATURE_VERIFICATION_IN_LOOP,
        SYMBOL_NEW_FOR_SHORT_LITERAL,
        UNBOUNDED_RECURSION,
        UNWRAP_ON_STORAGE_GET,
        VEC_WHERE_SLICE_COULD_BE_USED,
        VAL_CONVERSION_CHAIN,
        SOROBAN_INEFFICIENT_BYTES_CONCAT,
        DUPLICATE_STORAGE_KEY_CONSTRUCTION,
        OPTION_WRAPPING_IN_STORAGE,
        LEDGER_CONTEXT_READ_IN_LOOP,
        REDUNDANT_REQUIRE_AUTH,
        LARGE_CONSTANT_ARRAY,
        COLLECTION_LEN_IN_LOOP_CONDITION,
        CROSS_CONTRACT_RESULT_DISCARDED,
        REDUNDANT_VAL_CONVERSION,
        INSTANCE_STORAGE_WRITE_IN_LOOP,
        NESTED_LOOP_STORAGE_ACCESS,
        PERSISTENT_STORAGE_FOR_EPHEMERAL_DATA,
        REDUNDANT_ADDRESS_CLONE,
        BLIND_STORAGE_WRITE,
        BYTES_SLICE_COPY_IN_LOOP,
        EXCESSIVE_VEC_CAPACITY,
        DEPLOY_IN_LOOP,
        MAP_ITER_THEN_LOOKUP,
        STORAGE_WRITE_OF_UNCHANGED_VALUE,
        LARGE_VALUE_DECODED_FOR_ONE_FIELD,
        PERSISTENT_WRITE_WITHOUT_TTL_EXTENSION,
        ADDRESS_EQUALITY_VIA_TO_STRING,
        ADDRESS_FROM_STRING_IN_LOOP,
        BYTES_INDEXED_READ_IN_LOOP,
        SORT_IN_LOOP,
        COLLECTION_LEN_FROM_STORAGE,
        CRYPTO_HASH_OF_LOOP_INVARIANT,
        STRING_TYPE_AS_STORAGE_KEY,
        SYMBOL_TO_STRING_IN_LOOP,
        AUTHS_READ_IN_LOOP,
        REPEATED_INSTANCE_WRITE_SAME_KEY,
        HOST_CONTAINER_CLONE_IN_LOOP,
        INCLUDE_BYTES_IN_CONTRACT,
        BYTES_COMPARISON_VIA_ALLOCVEC,
        FORMATTED_ASSERT_PAYLOAD,
        STRING_FROM_STR_IN_LOOP,
        VEC_REMOVE_FRONT_IN_LOOP,
        HARDCODED_NETWORK_ID,
        TOKEN_TRANSFER_IN_LOOP,
        HOST_CONTAINER_CONSTRUCTION_IN_LOOP,
        MAP_CONTAINS_KEY_BEFORE_GET,
        STORAGE_HAS_BEFORE_GET,
        STORAGE_READ_AFTER_WRITE_SAME_KEY,
        VEC_INDEX_IN_LOOP,
    ]);

    // Restored with the pass implementations 3e70958 deleted.
    lint_store.register_late_pass(|_| Box::new(SorobanStorageInLoop));
    lint_store.register_late_pass(|_| {
        Box::new(soroban_redundant_storage_read::SorobanRedundantStorageRead)
    });
    lint_store.register_late_pass(|_| Box::new(storage_read_modify_write::StorageReadModifyWrite));
    lint_store.register_late_pass(|_| Box::new(RedundantEnvClone));
    lint_store.register_late_pass(|_| Box::new(UnnecessaryHostFunctionCall));
    lint_store.register_late_pass(|_| Box::new(HostInLoop));
    lint_store.register_late_pass(|_| Box::new(ContractCallInLoop));
    // Registration order determines diagnostic order; keep each pass where
    // its golden `.stderr` files expect it.
    lint_store.register_late_pass(|_| {
        Box::new(loop_invariant_storage_access::LoopInvariantStorageAccess)
    });
    lint_store.register_late_pass(|_| Box::new(SorobanInefficientBytesConcat));
    lint_store.register_late_pass(|_| Box::new(InefficientBytesConcat));
    lint_store.register_late_pass(|_| Box::new(UnnecessaryStringToBytes));
    lint_store.register_late_pass(|_| Box::new(BytesAppendInLoop));
    lint_store.register_late_pass(|_| Box::new(string_concat_in_loop::StringConcatInLoop));
    lint_store
        .register_late_pass(|_| Box::new(storage_write_without_read::StorageWriteWithoutRead));
    lint_store.register_late_pass(|_| Box::new(StorageKeyConstructionInLoop));
    lint_store.register_late_pass(|_| Box::new(MapInsertInLoop));
    lint_store.register_late_pass(|_| Box::new(SignatureVerificationInLoop));
    lint_store.register_late_pass(|_| Box::new(CryptoHashOfConstant));
    lint_store.register_late_pass(|_| Box::new(VecWhereSliceCouldBeUsed));
    lint_store.register_late_pass(|_| Box::new(val_conversion_chain::ValConversionChain));
    lint_store.register_late_pass(|_| Box::new(ExtendTtlInLoop));
    lint_store.register_late_pass(|_| Box::new(LinearScanInLoop));
    lint_store.register_late_pass(|_| Box::new(require_auth_in_loop::RequireAuthInLoop));
    lint_store.register_late_pass(|_| Box::new(SymbolNewForShortLiteral));
    lint_store.register_late_pass(|_| Box::new(PersistentReadWithoutTtlExtension));
    lint_store.register_late_pass(|_| Box::new(InstanceStorageForUnboundedData));
    lint_store.register_late_pass(|_| Box::new(unwrap_on_storage_get::UnwrapOnStorageGet));
    lint_store.register_late_pass(|_| Box::new(UnboundedRecursion::default()));

    // `formatted_panic_payload` needs the AST-level `format_args!` nodes to
    // tell a zero-argument `panic!("literal")` apart from a formatted
    // `panic!("{} ...", x)`: by the time a late pass runs the HIR only exposes
    // the desugared, opaque `Arguments::new_v1(...)` call. `FormatArgsCollector`
    // is an early pass that records the original AST nodes into a shared
    // `FormatArgsStorage`, which the late pass then queries.
    let format_args_storage = FormatArgsStorage::default();
    lint_store.register_early_pass({
        let format_args_storage = format_args_storage.clone();
        move || Box::new(FormatArgsCollector::new(format_args_storage.clone()))
    });
    lint_store.register_late_pass({
        let format_args_storage = format_args_storage.clone();
        move |_| Box::new(FormattedPanicPayload::new(format_args_storage.clone()))
    });
    lint_store.register_late_pass({
        let format_args_storage = format_args_storage.clone();
        move |_| {
            Box::new(formatted_assert_payload::FormattedAssertPayload::new(
                format_args_storage.clone(),
            ))
        }
    });

    lint_store.register_late_pass(|_| Box::new(discarded_storage_read::DiscardedStorageRead));
    lint_store
        .register_late_pass(|_| Box::new(ledger_context_read_in_loop::LedgerContextReadInLoop));
    lint_store
        .register_late_pass(|_| Box::new(option_wrapping_in_storage::OptionWrappingInStorage));
    lint_store.register_late_pass(|_| {
        Box::new(duplicate_storage_key_construction::DuplicateStorageKeyConstruction::default())
    });
    lint_store.register_late_pass(|_| Box::new(redundant_require_auth::RedundantRequireAuth));
    lint_store.register_late_pass(|_| Box::new(unbounded_input_loop::UnboundedInputLoop));
    lint_store.register_late_pass(|_| Box::new(large_constant_array::LargeConstantArray));
    lint_store.register_late_pass(|_| {
        Box::new(collection_len_in_loop_condition::CollectionLenInLoopCondition)
    });
    lint_store.register_late_pass(|_| {
        Box::new(cross_contract_result_discarded::CrossContractResultDiscarded)
    });
    lint_store.register_late_pass(|_| Box::new(redundant_val_conversion::RedundantValConversion));
    lint_store.register_late_pass(|_| {
        Box::new(instance_storage_write_in_loop::InstanceStorageWriteInLoop)
    });
    lint_store
        .register_late_pass(|_| Box::new(nested_loop_storage_access::NestedLoopStorageAccess));
    lint_store.register_late_pass(|_| {
        Box::new(persistent_storage_for_ephemeral_data::PersistentStorageForEphemeralData)
    });
    lint_store.register_late_pass(|_| Box::new(redundant_address_clone::RedundantAddressClone));
    lint_store.register_late_pass(|_| Box::new(blind_storage_write::BlindStorageWrite));
    lint_store.register_late_pass(|_| Box::new(bytes_slice_copy_in_loop::BytesSliceCopyInLoop));
    lint_store.register_late_pass(|_| Box::new(excessive_vec_capacity::ExcessiveVecCapacity));
    lint_store.register_late_pass(|_| Box::new(deploy_in_loop::DeployInLoop));
    lint_store.register_late_pass(|_| Box::new(map_iter_then_lookup::MapIterThenLookup));
    lint_store.register_late_pass(|_| {
        Box::new(storage_write_of_unchanged_value::StorageWriteOfUnchangedValue)
    });
    lint_store.register_late_pass(|_| {
        Box::new(large_value_decoded_for_one_field::LargeValueDecodedForOneField)
    });
    lint_store.register_late_pass(|_| {
        Box::new(persistent_write_without_ttl_extension::PersistentWriteWithoutTtlExtension)
    });
    lint_store.register_late_pass(|_| {
        Box::new(address_equality_via_to_string::AddressEqualityViaToString)
    });
    lint_store
        .register_late_pass(|_| Box::new(address_from_string_in_loop::AddressFromStringInLoop));
    lint_store.register_late_pass(|_| Box::new(bytes_indexed_read_in_loop::BytesIndexedReadInLoop));
    lint_store.register_late_pass(|_| Box::new(sort_in_loop::SortInLoop));
    lint_store
        .register_late_pass(|_| Box::new(collection_len_from_storage::CollectionLenFromStorage));
    lint_store
        .register_late_pass(|_| Box::new(crypto_hash_of_loop_invariant::CryptoHashOfLoopInvariant));
    lint_store.register_late_pass(|_| Box::new(string_type_as_storage_key::StringTypeAsStorageKey));
    lint_store.register_late_pass(|_| Box::new(symbol_to_string_in_loop::SymbolToStringInLoop));
    lint_store.register_late_pass(|_| Box::new(hardcoded_network_id::HardcodedNetworkId));
    lint_store.register_late_pass(|_| Box::new(auths_read_in_loop::AuthsReadInLoop));
    lint_store.register_late_pass(|_| {
        Box::new(repeated_instance_write_same_key::RepeatedInstanceWriteSameKey)
    });
    lint_store
        .register_late_pass(|_| Box::new(host_container_clone_in_loop::HostContainerCloneInLoop));
    lint_store.register_late_pass(|_| Box::new(include_bytes_in_contract::IncludeBytesInContract));
    lint_store.register_late_pass(|_| {
        Box::new(bytes_comparison_via_allocvec::BytesComparisonViaAllocvec)
    });
    lint_store.register_late_pass(|_| Box::new(string_from_str_in_loop::StringFromStrInLoop));
    lint_store.register_late_pass(|_| Box::new(vec_remove_front_in_loop::VecRemoveFrontInLoop));
    lint_store.register_late_pass(|_| Box::new(token_transfer_in_loop::TokenTransferInLoop));
    lint_store.register_late_pass(|_| {
        Box::new(host_container_construction_in_loop::HostContainerConstructionInLoop)
    });
    lint_store
        .register_late_pass(|_| Box::new(map_contains_key_before_get::MapContainsKeyBeforeGet));
    lint_store.register_late_pass(|_| Box::new(storage_has_before_get::StorageHasBeforeGet));
    lint_store.register_late_pass(|_| {
        Box::new(storage_read_after_write_same_key::StorageReadAfterWriteSameKey)
    });
    lint_store.register_late_pass(|_| Box::new(vec_index_in_loop::VecIndexInLoop));
}

// A `Host` handle is a VM-boundary object: obtaining one inside a loop pays
// the host-call cost on every iteration. The handle is normally stashed in a
// contract-static — recreating it per iteration is almost always a leftover
// from refactoring.
rustc_session::declare_lint! {
    pub HOST_IN_LOOP,
    Warn,
    "use of Host object inside a loop"
}

// Soroban `String` is immutable: each concatenation allocates a fresh buffer
// and copies, so doing it inside a loop performs O(n^2) byte copies — the
// same quadratic growth `BYTES_APPEND_IN_LOOP` catches for `Bytes`/`Vec`/`Map`.
rustc_session::declare_lint! {
    pub STRING_CONCAT_IN_LOOP,
    Warn,
    "repeatedly concatenating a soroban String inside a loop"
}

rustc_session::declare_lint! {
    pub CRYPTO_HASH_OF_CONSTANT,
    Warn,
    "cryptographic hash of a compile-time constant value"
}

rustc_session::declare_lint! {
    pub SOROBAN_STORAGE_IN_LOOP,
    Deny,
    "storage operations inside a loop"
}

rustc_session::declare_lint! {
    pub REDUNDANT_ENV_CLONE,
    Warn,
    "redundant clone on Env object"
}

rustc_session::declare_lint! {
    pub UNNECESSARY_HOST_FUNCTION_CALL,
    Warn,
    "unnecessary host function call inside loop"
}

rustc_session::declare_lint! {
    pub SOROBAN_REDUNDANT_STORAGE_READ,
    Warn,
    "multiple sequential reads of the same storage key without modification"
}

rustc_session::declare_lint! {
    pub STORAGE_READ_MODIFY_WRITE,
    Warn,
    "performs two or more read-modify-write cycles on the same storage key"
}

rustc_session::declare_lint! {
    pub STORAGE_WRITE_WITHOUT_READ,
    Warn,
    "storage write without a corresponding read"
}

rustc_session::declare_lint! {
    pub DISCARDED_STORAGE_READ,
    Warn,
    "reads from storage whose result is never used"
}

rustc_session::declare_lint! {
    pub INSTANCE_STORAGE_FOR_UNBOUNDED_DATA,
    Warn,
    "unbounded collection written to instance storage"
}

rustc_session::declare_lint! {
    pub PERSISTENT_READ_WITHOUT_TTL_EXTENSION,
    Warn,
    "persistent storage read without TTL extension — archival cost cliff"
}

rustc_session::declare_lint! {
    pub LOOP_INVARIANT_STORAGE_ACCESS,
    Warn,
    "storage operation inside a loop whose operands are provably loop-invariant"
}

rustc_session::declare_lint! {
    pub STORAGE_KEY_CONSTRUCTION_IN_LOOP,
    Warn,
    "storage key constructed inside a loop body where it could be hoisted"
}

rustc_session::declare_lint! {
    pub BYTES_APPEND_IN_LOOP,
    Warn,
    "repeatedly growing SDK containers inside loops"
}

rustc_session::declare_lint! {
    pub UNBOUNDED_INPUT_LOOP,
    Warn,
    "loop bound derived from untrusted input with storage write in body"
}

rustc_session::declare_lint! {
    pub UNNECESSARY_STRING_TO_BYTES,
    Warn,
    "performs unnecessary string to bytes conversion"
}

rustc_session::declare_lint! {
    pub MAP_INSERT_IN_LOOP,
    Warn,
    "Map::insert called inside a loop"
}

rustc_session::declare_lint! {
    pub BLIND_STORAGE_WRITE,
    Warn,
    "blind storage write overwrites a previously written key without reading it back"
}

rustc_session::declare_lint! {
    pub BYTES_SLICE_COPY_IN_LOOP,
    Warn,
    "repeatedly copying a sub-slice of `Bytes` inside a loop"
}

rustc_session::declare_lint! {
    pub EXCESSIVE_VEC_CAPACITY,
    Warn,
    "excessive pre-allocation capacity in Soroban Vec"
}

rustc_session::declare_lint! {
    pub DEPLOY_IN_LOOP,
    Warn,
    "contract deployment inside a loop"
}

rustc_session::declare_lint! {
    pub MAP_ITER_THEN_LOOKUP,
    Warn,
    "iterating map keys and looking up each key is quadratic"
}

rustc_session::declare_lint! {
    pub STORAGE_WRITE_OF_UNCHANGED_VALUE,
    Warn,
    "writing an unchanged value back to storage"
}

rustc_session::declare_lint! {
    pub LARGE_VALUE_DECODED_FOR_ONE_FIELD,
    Warn,
    "decoding a large stored value to read only a single field"
}

rustc_session::declare_lint! {
    pub PERSISTENT_WRITE_WITHOUT_TTL_EXTENSION,
    Warn,
    "persistent storage write without TTL extension — archival cost cliff"
}

rustc_session::declare_lint! {
    pub INEFFICIENT_BYTES_CONCAT,
    Warn,
    "inefficient bytes concatenation"
}

rustc_session::declare_lint! {
    pub CONTRACT_CALL_IN_LOOP,
    Warn,
    "cross-contract invocation inside a loop"
}

rustc_session::declare_lint! {
    pub EXTEND_TTL_IN_LOOP,
    Warn,
    "extend_ttl called inside a loop"
}

rustc_session::declare_lint! {
    pub FORMATTED_PANIC_PAYLOAD,
    Warn,
    "format!, formatted panic!, or expect(&format!(..)) pulls string-formatting machinery into a contract"
}

rustc_session::declare_lint! {
    pub LINEAR_SCAN_IN_LOOP,
    Warn,
    "linear scan on collection inside a loop — O(n²) cost"
}

rustc_session::declare_lint! {
    pub REQUIRE_AUTH_IN_LOOP,
    Warn,
    "Address::require_auth or require_auth_for_args called inside a loop"
}

rustc_session::declare_lint! {
    pub SIGNATURE_VERIFICATION_IN_LOOP,
    Warn,
    "signature verification performed inside a loop"
}

rustc_session::declare_lint! {
    pub SYMBOL_NEW_FOR_SHORT_LITERAL,
    Warn,
    "Symbol::new used with a short literal that could use symbol_short! macro"
}

rustc_session::declare_lint! {
    pub UNBOUNDED_RECURSION,
    Warn,
    "unbounded recursion driven by caller-supplied input"
}

rustc_session::declare_lint! {
    pub UNWRAP_ON_STORAGE_GET,
    Warn,
    "unwrap or expect directly on a storage read — panics on a missing or expired key"
}

rustc_session::declare_lint! {
    pub VEC_WHERE_SLICE_COULD_BE_USED,
    Warn,
    "soroban_sdk::Vec passed by value where a native Rust slice would suffice"
}

rustc_session::declare_lint! {
    pub VAL_CONVERSION_CHAIN,
    Warn,
    "a value shuttled through `Val` three or more times across a binding chain"
}

rustc_session::declare_lint! {
    pub SOROBAN_INEFFICIENT_BYTES_CONCAT,
    Warn,
    "inefficient Bytes concatenation inside a loop"
}

rustc_session::declare_lint! {
    pub DUPLICATE_STORAGE_KEY_CONSTRUCTION,
    Warn,
    "constructs the same storage key expression in multiple function bodies"
}

rustc_session::declare_lint! {
    pub OPTION_WRAPPING_IN_STORAGE,
    Warn,
    "stores an Option<T> in storage where the key already models absence"
}

rustc_session::declare_lint! {
    pub LEDGER_CONTEXT_READ_IN_LOOP,
    Warn,
    "reads a ledger context value inside a loop when it cannot change during the invocation"
}

rustc_session::declare_lint! {
    pub REDUNDANT_REQUIRE_AUTH,
    Warn,
    "require_auth called more than once on the same address in a single function body"
}

rustc_session::declare_lint! {
    pub LARGE_CONSTANT_ARRAY,
    Warn,
    "embedding a large constant array in contract code"
}

rustc_session::declare_lint! {
    pub COLLECTION_LEN_IN_LOOP_CONDITION,
    Warn,
    "collection len() called in a loop condition without mutation"
}

rustc_session::declare_lint! {
    pub CROSS_CONTRACT_RESULT_DISCARDED,
    Warn,
    "cross-contract call result discarded"
}

// A `Val`-boundary conversion that lands on a type it started from — either a
// straight `T -> T` no-op or a `T -> Val -> T` round trip inside one expression
// — pays metered host calls to hand back the value it was given. Three or more
// hops belong to `VAL_CONVERSION_CHAIN`; this lint owns the one- and two-hop
// cases.
rustc_session::declare_lint! {
    pub REDUNDANT_VAL_CONVERSION,
    Warn,
    "a value converted into the type it already has, or bounced through `Val` and back in one expression"
}

rustc_session::declare_lint! {
    pub INSTANCE_STORAGE_WRITE_IN_LOOP,
    Warn,
    "instance storage written inside a loop"
}

// A storage access two loops deep costs O(n*m) host calls. That is a different
// order of magnitude from the single-loop case `soroban_storage_in_loop`
// reports, so this lint is an error rather than a warning.
rustc_session::declare_lint! {
    pub NESTED_LOOP_STORAGE_ACCESS,
    Deny,
    "storage operation inside a nested loop — cost is O(n·m)"
}

rustc_session::declare_lint! {
    pub PERSISTENT_STORAGE_FOR_EPHEMERAL_DATA,
    Warn,
    "persistent storage write is removed on every path through the function"
}

rustc_session::declare_lint! {
    pub REDUNDANT_ADDRESS_CLONE,
    Warn,
    "redundant clone on Address object"
}

rustc_session::declare_lint! {
    pub ADDRESS_EQUALITY_VIA_TO_STRING,
    Warn,
    "compares Address values through their string representations"
}

rustc_session::declare_lint! {
    pub ADDRESS_FROM_STRING_IN_LOOP,
    Warn,
    "Address::from_string called inside a loop"
}

rustc_session::declare_lint! {
    pub BYTES_INDEXED_READ_IN_LOOP,
    Warn,
    "per-byte Bytes::get call inside a loop"
}

rustc_session::declare_lint! {
    pub SORT_IN_LOOP,
    Warn,
    "sorting a Soroban Vec inside a loop"
}

rustc_session::declare_lint! {
    pub COLLECTION_LEN_FROM_STORAGE,
    Warn,
    "stored collection loaded from storage only to call len()"
}

rustc_session::declare_lint! {
    pub CRYPTO_HASH_OF_LOOP_INVARIANT,
    Warn,
    "cryptographic hash of a loop-invariant value inside a loop"
}

rustc_session::declare_lint! {
    pub STRING_TYPE_AS_STORAGE_KEY,
    Warn,
    "String storage key uses a short literal where a Symbol would do"
}

rustc_session::declare_lint! {
    pub SYMBOL_TO_STRING_IN_LOOP,
    Warn,
    "Symbol::to_string called inside a loop"
}

rustc_session::declare_lint! {
    pub AUTHS_READ_IN_LOOP,
    Warn,
    "calling env.auths() inside a loop"
}

rustc_session::declare_lint! {
    pub REPEATED_INSTANCE_WRITE_SAME_KEY,
    Warn,
    "repeated instance storage write to the same key"
}

rustc_session::declare_lint! {
    pub HOST_CONTAINER_CLONE_IN_LOOP,
    Warn,
    "cloning a host container inside a loop"
}

rustc_session::declare_lint! {
    pub INCLUDE_BYTES_IN_CONTRACT,
    Warn,
    "include_bytes! or include_str! data embedded in contract code"
}

rustc_session::declare_lint! {
    pub BYTES_COMPARISON_VIA_ALLOCVEC,
    Warn,
    "comparing Bytes values through to_allocvec allocates both operands"
}

rustc_session::declare_lint! {
    pub FORMATTED_ASSERT_PAYLOAD,
    Warn,
    "assert macro formats its failure message eagerly"
}

rustc_session::declare_lint! {
    pub STRING_FROM_STR_IN_LOOP,
    Warn,
    "String::from_str with a constant value inside a loop"
}

rustc_session::declare_lint! {
    pub VEC_REMOVE_FRONT_IN_LOOP,
    Warn,
    "Vec::remove(0) inside a loop"
}

rustc_session::declare_lint! {
    pub HARDCODED_NETWORK_ID,
    Warn,
    "a network id or passphrase compared against a hardcoded literal"
}

rustc_session::declare_lint! {
    pub TOKEN_TRANSFER_IN_LOOP,
    Warn,
    "token transfer inside a loop"
}

rustc_session::declare_lint! {
    pub HOST_CONTAINER_CONSTRUCTION_IN_LOOP,
    Warn,
    "host container constructed inside a loop"
}

rustc_session::declare_lint! {
    pub MAP_CONTAINS_KEY_BEFORE_GET,
    Warn,
    "contains_key probe followed by get on the same map key"
}

rustc_session::declare_lint! {
    pub STORAGE_HAS_BEFORE_GET,
    Warn,
    "storage has() probe before get() of the same key"
}

rustc_session::declare_lint! {
    pub STORAGE_READ_AFTER_WRITE_SAME_KEY,
    Warn,
    "storage read after writing the same key re-reads a value already available"
}

rustc_session::declare_lint! {
    pub VEC_INDEX_IN_LOOP,
    Warn,
    "indexing a Soroban Vec by its own loop variable inside the loop"
}

pub struct SorobanCostLints;

#[derive(Debug, Clone, Copy)]
pub enum LintCategory {
    Storage,
    Compute,
    Memory,
    Host,
    Security,
}

impl LintCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            LintCategory::Storage => "Storage",
            LintCategory::Compute => "Compute",
            LintCategory::Memory => "Memory",
            LintCategory::Host => "Host",
            LintCategory::Security => "Security",
        }
    }
}

pub struct LintMeta {
    pub name: &'static str,
    pub category: LintCategory,
    pub description: &'static str,
    pub rationale: &'static str,
}

pub const LINT_METADATA: &[LintMeta] = &[
    LintMeta {
        name: "crypto_hash_of_constant",
        category: LintCategory::Compute,
        description: "cryptographic hash of a compile-time constant value",
        rationale: "Hashing a value fixed at compile time repeats the same host-function work on every invocation; the digest can be precomputed once and embedded.",
    },
    LintMeta {
        name: "host_in_loop",
        category: LintCategory::Compute,
        description: "use of Host object inside a loop",
        rationale: "Obtaining a Host handle crosses the VM boundary; doing it per iteration pays that cost every time for a handle that does not change.",
    },
    LintMeta {
        name: "string_concat_in_loop",
        category: LintCategory::Memory,
        description: "repeatedly concatenating a soroban String inside a loop",
        rationale: "Soroban String is immutable, so each concatenation allocates and copies the whole buffer; in a loop that is O(n^2) byte copies.",
    },
    LintMeta {
        name: "redundant_require_auth",
        category: LintCategory::Compute,
        description: "require_auth called more than once on the same address in a single function body",
        rationale: "require_auth walks the authorization tree and verifies signatures; calling it twice on the same address costs twice and proves nothing new.",
    },
    LintMeta {
        name: "soroban_storage_in_loop",
        category: LintCategory::Storage,
        description: "storage operations inside a loop",
        rationale: "Storage operations are extremely expensive in Soroban; performing them inside loops can quickly exhaust budget.",
    },
    LintMeta {
        name: "redundant_env_clone",
        category: LintCategory::Host,
        description: "redundant clone on Env object",
        rationale: "Env is a cheap handle and cloning it repeatedly adds overhead.",
    },
    LintMeta {
        name: "unnecessary_host_function_call",
        category: LintCategory::Host,
        description: "unnecessary host function call inside loop",
        rationale: "Host function calls cross the Wasm boundary and consume CPU.",
    },
    LintMeta {
        name: "soroban_redundant_storage_read",
        category: LintCategory::Storage,
        description: "multiple sequential reads of the same storage key without modification",
        rationale: "Repeatedly reading the same storage entry without intervening writes wastes ledger IO and CPU.",
    },
    LintMeta {
        name: "storage_read_modify_write",
        category: LintCategory::Storage,
        description: "performs two or more read-modify-write cycles on the same storage key",
        rationale: "A second full read-modify-write cycle on one key pays two metered storage operations for a value that never left the host; read once, accumulate, write once.",
    },
    LintMeta {
        name: "storage_write_without_read",
        category: LintCategory::Storage,
        description: "storage write without a corresponding read",
        rationale: "Blind writes can overwrite state accidentally and lack update guards.",
    },
    LintMeta {
        name: "discarded_storage_read",
        category: LintCategory::Storage,
        description: "reads from storage whose result is never used",
        rationale: "Storage reads are among the most expensive operations in Soroban; reading data without using it wastes ledger bandwidth and gas with zero behavioral purpose.",
    },
    LintMeta {
        name: "instance_storage_for_unbounded_data",
        category: LintCategory::Storage,
        description: "unbounded collection written to instance storage",
        rationale: "Instance storage has a strict 64KB footprint limit and shares contract TTL.",
    },
    LintMeta {
        name: "persistent_read_without_ttl_extension",
        category: LintCategory::Storage,
        description: "persistent storage read without TTL extension — archival cost cliff",
        rationale: "Persistent entries expire if their TTL is not extended, risking archival.",
    },
    LintMeta {
        name: "loop_invariant_storage_access",
        category: LintCategory::Storage,
        description: "storage operation inside a loop whose operands are provably loop-invariant",
        rationale: "Invariants should be hoisted outside the loop.",
    },
    LintMeta {
        name: "storage_key_construction_in_loop",
        category: LintCategory::Storage,
        description: "storage key constructed inside a loop body where it could be hoisted",
        rationale: "Key construction inside loops wastes CPU.",
    },
    LintMeta {
        name: "bytes_append_in_loop",
        category: LintCategory::Memory,
        description: "repeatedly growing SDK containers inside loops",
        rationale: "Reallocating memory inside loops is inefficient.",
    },
    LintMeta {
        name: "unbounded_input_loop",
        category: LintCategory::Compute,
        description: "loop bound derived from untrusted input with storage write in body",
        rationale: "Loops controlled by untrusted input can cause excessive execution cost.",
    },
    LintMeta {
        name: "unnecessary_string_to_bytes",
        category: LintCategory::Memory,
        description: "performs unnecessary string to bytes conversion",
        rationale: "Unnecessary string-to-bytes conversions waste CPU cycles.",
    },
    LintMeta {
        name: "map_insert_in_loop",
        category: LintCategory::Compute,
        description: "Map::insert called inside a loop",
        rationale: "Map insertions inside loops can be expensive.",
    },
    LintMeta {
        name: "inefficient_bytes_concat",
        category: LintCategory::Memory,
        description: "inefficient bytes concatenation",
        rationale: "Concatenating bytes inefficiently leads to high memory overhead.",
    },
    LintMeta {
        name: "contract_call_in_loop",
        category: LintCategory::Compute,
        description: "cross-contract invocation inside a loop",
        rationale: "Contract calls inside loops multiply cross-contract overhead.",
    },
    LintMeta {
        name: "extend_ttl_in_loop",
        category: LintCategory::Storage,
        description: "extend_ttl called inside a loop",
        rationale: "Extending TTL inside loops is redundant and costly.",
    },
    LintMeta {
        name: "formatted_panic_payload",
        category: LintCategory::Compute,
        description: "format!, formatted panic!, or expect(&format!(..)) pulls string-formatting machinery into a contract",
        rationale: "Formatted panic strings consume unnecessary memory and CPU.",
    },
    LintMeta {
        name: "linear_scan_in_loop",
        category: LintCategory::Compute,
        description: "linear scan on collection inside a loop — O(n²) cost",
        rationale: "Linear scans inside loops degrade algorithmic complexity.",
    },
    LintMeta {
        name: "require_auth_in_loop",
        category: LintCategory::Security,
        description: "Address::require_auth or require_auth_for_args called inside a loop",
        rationale: "Authorization checks inside loops repeat expensive signature validations.",
    },
    LintMeta {
        name: "signature_verification_in_loop",
        category: LintCategory::Security,
        description: "signature verification performed inside a loop",
        rationale: "Signature verifications are computationally heavy.",
    },
    LintMeta {
        name: "symbol_new_for_short_literal",
        category: LintCategory::Compute,
        description: "Symbol::new used with a short literal that could use symbol_short! macro",
        rationale: "Use symbol_short! macro instead of Symbol::new for short literals.",
    },
    LintMeta {
        name: "unbounded_recursion",
        category: LintCategory::Compute,
        description: "unbounded recursion driven by caller-supplied input",
        rationale: "Recursion without bounds can overflow stack and exhaust resources.",
    },
    LintMeta {
        name: "unwrap_on_storage_get",
        category: LintCategory::Storage,
        description: "unwrap or expect directly on a storage read — panics on a missing or expired key",
        rationale: "Unwrapping optional storage gets can cause unexpected contract panics when keys are absent.",
    },
    LintMeta {
        name: "vec_where_slice_could_be_used",
        category: LintCategory::Memory,
        description: "soroban_sdk::Vec passed by value where a native Rust slice would suffice",
        rationale: "Slices avoid unnecessary heap allocations.",
    },
    LintMeta {
        name: "val_conversion_chain",
        category: LintCategory::Compute,
        description: "a value shuttled through `Val` three or more times across a binding chain",
        rationale: "Each `Val`-boundary crossing is a metered host call plus a (de)serialisation; a chain of hops moves one value across the boundary repeatedly where a direct conversion would cross it once.",
    },
    LintMeta {
        name: "soroban_inefficient_bytes_concat",
        category: LintCategory::Memory,
        description: "inefficient Bytes concatenation inside a loop",
        rationale: "Inefficient bytes concatenation in Soroban environment.",
    },
    LintMeta {
        name: "duplicate_storage_key_construction",
        category: LintCategory::Storage,
        description: "constructs the same storage key expression in multiple function bodies",
        rationale: "Rebuilding the same key across functions wastes the symbol-construction host call and introduces independent chances to typo the key into a silent, undebuggable state bug.",
    },
    LintMeta {
        name: "option_wrapping_in_storage",
        category: LintCategory::Storage,
        description: "stores an Option<T> in storage where the key already models absence",
        rationale: "Storage already models absence — a missing key returns None. Storing Option<T> creates a redundant three-state model.",
    },
    LintMeta {
        name: "ledger_context_read_in_loop",
        category: LintCategory::Compute,
        description: "reads a ledger context value inside a loop when it cannot change during the invocation",
        rationale: "Ledger context values are invariant during a single invocation; reading them in a loop performs repeated host calls for the same value.",
    },
    LintMeta {
        name: "large_constant_array",
        category: LintCategory::Memory,
        description: "embedding a large constant array in contract code",
        rationale: "Embedding large constant arrays in the contract code increases Wasm binary size, which drives up deployment costs and loads. Consider using host-managed Bytes or storing large data in persistent storage.",
    },
    LintMeta {
        name: "collection_len_in_loop_condition",
        category: LintCategory::Compute,
        description: "collection len() called in a loop condition without mutation",
        rationale: "len() on a Soroban Vec or Map is a host call; re-evaluating it in a while condition pays that host call on every iteration for a length that cannot change when the loop never mutates the collection.",
    },
    LintMeta {
        name: "cross_contract_result_discarded",
        category: LintCategory::Compute,
        description: "cross-contract call result discarded",
        rationale: "A cross-contract invocation pays host dispatch, a fresh VM context for the callee and conversion of the return value across the boundary; discarding that value pays the full cost for an answer that is thrown away.",
    },
    LintMeta {
        name: "redundant_val_conversion",
        category: LintCategory::Compute,
        description: "a value converted into the type it already has, or bounced through `Val` and back in one expression",
        rationale: "Each `Val`-boundary crossing is a metered host call plus a (de)serialisation; a conversion to the same type, or a `T -> Val -> T` round trip in one expression, pays those crossings to hand back the value it started with.",
    },
    LintMeta {
        name: "instance_storage_write_in_loop",
        category: LintCategory::Storage,
        description: "instance storage written inside a loop",
        rationale: "Instance storage travels with the contract instance and every write is paid for again by the next reader; writing it once per iteration multiplies the ledger write cost by the trip count for a value only its last write makes visible.",
    },
    LintMeta {
        name: "nested_loop_storage_access",
        category: LintCategory::Storage,
        description: "storage operation inside a nested loop — cost is O(n·m)",
        rationale: "A storage access two loops deep costs the product of both trip counts in metered host calls, so its cost is multiplicative rather than linear and almost never intentional.",
    },
    LintMeta {
        name: "persistent_storage_for_ephemeral_data",
        category: LintCategory::Storage,
        description: "persistent storage write is removed on every path through the function",
        rationale: "A persistent entry that is written and removed again before the call returns never outlives the invocation; temporary storage serves the same call without paying the archival write and the rent that keeps the entry alive.",
    },
    LintMeta {
        name: "redundant_address_clone",
        category: LintCategory::Host,
        description: "redundant clone on Address object",
        rationale: "Address is a host-object handle, and cloning it crosses the host boundary; when the original is never read again the copy buys nothing.",
    },
    LintMeta {
        name: "blind_storage_write",
        category: LintCategory::Storage,
        description: "blind storage write overwrites a previously written key without reading it back",
        rationale: "A second write to a key the function already wrote, with no read in between, discards the first store; the contract pays two metered writes for one surviving value, which usually means dead work or a missing read.",
    },
    LintMeta {
        name: "bytes_slice_copy_in_loop",
        category: LintCategory::Memory,
        description: "repeatedly copying a sub-slice of `Bytes` inside a loop",
        rationale: "Bytes::slice and the copy-range methods allocate and copy through a metered host call; doing that per iteration turns a linear traversal of the payload into O(n^2) bytes of host traffic.",
    },
    LintMeta {
        name: "excessive_vec_capacity",
        category: LintCategory::Memory,
        description: "excessive pre-allocation capacity in Soroban Vec",
        rationale: "Pre-allocating host-side Vec capacity far beyond what the contract can fill is billed at allocation time; starting empty and growing on demand keeps the metered footprint proportional to the data actually stored.",
    },
    LintMeta {
        name: "deploy_in_loop",
        category: LintCategory::Host,
        description: "contract deployment inside a loop",
        rationale: "Contract deployment and Wasm instantiation are among the most expensive host operations; deploying inside a loop multiplies that overhead per iteration.",
    },
    LintMeta {
        name: "map_iter_then_lookup",
        category: LintCategory::Compute,
        description: "iterating map keys and looking up each key is quadratic",
        rationale: "Iterating map.keys() and calling .get() or .get_unchecked() for each key performs repeated O(log n) lookups. Using map.iter() iterates entries directly in O(n).",
    },
    LintMeta {
        name: "storage_write_of_unchanged_value",
        category: LintCategory::Storage,
        description: "writing an unchanged value back to storage",
        rationale: "Reading a value from storage and writing it back unchanged pays a metered host write and entry rent for identical data; guard the write with an inequality check or omit the write.",
    },
    LintMeta {
        name: "large_value_decoded_for_one_field",
        category: LintCategory::Storage,
        description: "decoding a large stored value to read only a single field",
        rationale: "Deserializing an entire multi-field struct to read only a single field decodes unused fields into memory, wasting CPU cycles and host allocations.",
    },
    LintMeta {
        name: "persistent_write_without_ttl_extension",
        category: LintCategory::Storage,
        description: "persistent storage write without TTL extension — archival cost cliff",
        rationale: "Writing to persistent storage without extending its TTL leaves the entry vulnerable to premature archiving, which forces an expensive restoration transaction.",
    },
    LintMeta {
        name: "address_equality_via_to_string",
        category: LintCategory::Memory,
        description: "compares Address values through their string representations",
        rationale: "Converting both addresses to strings allocates values only to compare their contents; Address equality performs a direct host comparison without those allocations.",
    },
    LintMeta {
        name: "address_from_string_in_loop",
        category: LintCategory::Host,
        description: "Address::from_string called inside a loop",
        rationale: "Parsing and validating an unchanged strkey on every iteration repeats host work and constructs the same Address handle; parse it once before the loop.",
    },
    LintMeta {
        name: "bytes_indexed_read_in_loop",
        category: LintCategory::Compute,
        description: "per-byte Bytes::get call inside a loop",
        rationale: "Reading a Soroban Bytes value one index at a time crosses the host boundary and checks bounds per byte; a native bulk copy avoids repeated host reads.",
    },
    LintMeta {
        name: "sort_in_loop",
        category: LintCategory::Compute,
        description: "sorting a Soroban Vec inside a loop",
        rationale: "Sorting a host collection on each iteration repeats metered collection work; sort once outside the loop when its contents are invariant.",
    },
    LintMeta {
        name: "collection_len_from_storage",
        category: LintCategory::Storage,
        description: "stored collection loaded from storage only to call len()",
        rationale: "Decoding a whole stored collection just to ask whether it is empty pays full ledger read and host decode costs; `has` or a stored counter answers the same question for far less.",
    },
    LintMeta {
        name: "crypto_hash_of_loop_invariant",
        category: LintCategory::Compute,
        description: "cryptographic hash of a loop-invariant value inside a loop",
        rationale: "Hashing a value that does not change between iterations repeats the same expensive metered host hash on every iteration; the digest can be computed once before the loop.",
    },
    LintMeta {
        name: "string_type_as_storage_key",
        category: LintCategory::Storage,
        description: "String storage key uses a short literal where a Symbol would do",
        rationale: "A String key encodes its entire byte length into every ledger entry and is hashed on every access; a Symbol or fixed-width integer key is strictly cheaper for short literals.",
    },
    LintMeta {
        name: "symbol_to_string_in_loop",
        category: LintCategory::Compute,
        description: "Symbol::to_string called inside a loop",
        rationale: "Symbol::to_string allocates a fresh host String on every call, so converting inside a loop allocates once per iteration for a value that can usually be compared directly or created once.",
    },
    LintMeta {
        name: "auths_read_in_loop",
        category: LintCategory::Host,
        description: "calling env.auths() inside a loop",
        rationale: "env.auths() copies the authorization tree per call even though the authorized set is fixed before execution; calling it inside a loop multiplies host costs unnecessarily.",
    },
    LintMeta {
        name: "repeated_instance_write_same_key",
        category: LintCategory::Storage,
        description: "repeated instance storage write to the same key",
        rationale: "Each instance storage write rewrites the entire instance storage map and incurs ledger write costs; writing to the same key multiple times in a single function wastes fees on intermediate values that are overwritten before the invocation finishes.",
    },
    LintMeta {
        name: "host_container_clone_in_loop",
        category: LintCategory::Memory,
        description: "cloning a host container inside a loop",
        rationale: "Cloning a host container (Vec, Map, Bytes, String) deep-copies the host object every iteration; borrowing the container or hoisting the clone avoids repeated host allocations.",
    },
    LintMeta {
        name: "include_bytes_in_contract",
        category: LintCategory::Memory,
        description: "include_bytes! or include_str! data embedded in contract code",
        rationale: "Embedding data files into the contract using include_bytes! or include_str! inflates Wasm bytecode size and increases deployment fees; load the data from storage or pass it as an invocation argument instead.",
    },
    LintMeta {
        name: "bytes_comparison_via_allocvec",
        category: LintCategory::Memory,
        description: "comparing Bytes values through to_allocvec allocates both operands",
        rationale: "Converting both Bytes values to guest Vec<u8> copies them into two new heap buffers for one comparison; a direct Bytes comparison stays on the host and allocates nothing.",
    },
    LintMeta {
        name: "formatted_assert_payload",
        category: LintCategory::Compute,
        description: "assert macro formats its failure message eagerly",
        rationale: "A formatted assertion expands to core::fmt machinery that is linked into the contract and run on every check, even though the message is only needed on failure; a plain assertion or panic_with_error! with a contract error code avoids both costs.",
    },
    LintMeta {
        name: "string_from_str_in_loop",
        category: LintCategory::Host,
        description: "String::from_str with a constant value inside a loop",
        rationale: "Building a host String from the same literal or constant on every iteration repeats metered encoding and validation; the value can be built once before the loop.",
    },
    LintMeta {
        name: "vec_remove_front_in_loop",
        category: LintCategory::Compute,
        description: "Vec::remove(0) inside a loop",
        rationale: "Removing the first element shifts every remaining element in the host Vec, so a drain costs O(n^2) copies; accumulating in a native Vec and rebuilding once avoids the repeated shifts.",
    },
    LintMeta {
        name: "hardcoded_network_id",
        category: LintCategory::Security,
        description: "a network id or passphrase compared against a hardcoded literal",
        rationale: "A literal network id or passphrase binds the contract to one network and to the value that network had when it was written; reading it from the ledger keeps a single build correct on public, testnet and any future network instead of failing safely only on the one it was compiled against.",
    },
    LintMeta {
        name: "token_transfer_in_loop",
        category: LintCategory::Compute,
        description: "token transfer inside a loop",
        rationale: "A token transfer crosses into another contract and writes at least two ledger entries; repeating one per iteration multiplies the most expensive operations a contract can perform.",
    },
    LintMeta {
        name: "host_container_construction_in_loop",
        category: LintCategory::Memory,
        description: "host container constructed inside a loop",
        rationale: "Constructing Vec, Map or Bytes inside a loop allocates a fresh host object and object-table handle on every iteration; hoisting or reusing the container avoids the churn.",
    },
    LintMeta {
        name: "map_contains_key_before_get",
        category: LintCategory::Compute,
        description: "contains_key probe followed by get on the same map key",
        rationale: "get() already returns Option, so probing the same key with contains_key first pays a second metered host map lookup on the hit path.",
    },
    LintMeta {
        name: "storage_has_before_get",
        category: LintCategory::Storage,
        description: "storage has() probe before get() of the same key",
        rationale: "A has() condition followed by get() of the same key reads the same ledger entry twice; get() already answers the presence question.",
    },
    LintMeta {
        name: "storage_read_after_write_same_key",
        category: LintCategory::Storage,
        description: "storage read after writing the same key re-reads a value already available",
        rationale: "Reading back a key just written re-decodes a value the contract already owns and pays a second metered ledger read; reuse the written value instead.",
    },
    LintMeta {
        name: "vec_index_in_loop",
        category: LintCategory::Compute,
        description: "indexing a Soroban Vec by its own loop variable inside the loop",
        rationale: "A Soroban Vec stores its elements on the host side, so each indexed read is a metered host call; walking a collection by index pays one crossing per element for work the loop can do by iterating the collection or copying it out once.",
    },
];

dylint_lint_impl! {
    SorobanCostLints,
    [
        SOROBAN_STORAGE_IN_LOOP,
        CRYPTO_HASH_OF_CONSTANT,
        HOST_IN_LOOP,
        STRING_CONCAT_IN_LOOP,
        REDUNDANT_ENV_CLONE,
        UNNECESSARY_HOST_FUNCTION_CALL,
        SOROBAN_REDUNDANT_STORAGE_READ,
        STORAGE_READ_MODIFY_WRITE,
        STORAGE_WRITE_WITHOUT_READ,
        DISCARDED_STORAGE_READ,
        INSTANCE_STORAGE_FOR_UNBOUNDED_DATA,
        PERSISTENT_READ_WITHOUT_TTL_EXTENSION,
        LOOP_INVARIANT_STORAGE_ACCESS,
        STORAGE_KEY_CONSTRUCTION_IN_LOOP,
        BYTES_APPEND_IN_LOOP,
        UNBOUNDED_INPUT_LOOP,
        UNNECESSARY_STRING_TO_BYTES,
        MAP_INSERT_IN_LOOP,
        INEFFICIENT_BYTES_CONCAT,
        CONTRACT_CALL_IN_LOOP,
        EXTEND_TTL_IN_LOOP,
        FORMATTED_PANIC_PAYLOAD,
        LINEAR_SCAN_IN_LOOP,
        REQUIRE_AUTH_IN_LOOP,
        SIGNATURE_VERIFICATION_IN_LOOP,
        SYMBOL_NEW_FOR_SHORT_LITERAL,
        UNBOUNDED_RECURSION,
        UNWRAP_ON_STORAGE_GET,
        VEC_WHERE_SLICE_COULD_BE_USED,
        VAL_CONVERSION_CHAIN,
        SOROBAN_INEFFICIENT_BYTES_CONCAT,
        DUPLICATE_STORAGE_KEY_CONSTRUCTION,
        OPTION_WRAPPING_IN_STORAGE,
        LEDGER_CONTEXT_READ_IN_LOOP,
        REDUNDANT_REQUIRE_AUTH,
        LARGE_CONSTANT_ARRAY,
        COLLECTION_LEN_IN_LOOP_CONDITION,
        CROSS_CONTRACT_RESULT_DISCARDED,
        REDUNDANT_VAL_CONVERSION,
        INSTANCE_STORAGE_WRITE_IN_LOOP,
        NESTED_LOOP_STORAGE_ACCESS,
        PERSISTENT_STORAGE_FOR_EPHEMERAL_DATA,
        REDUNDANT_ADDRESS_CLONE,
        BLIND_STORAGE_WRITE,
        BYTES_SLICE_COPY_IN_LOOP,
        EXCESSIVE_VEC_CAPACITY,
        DEPLOY_IN_LOOP,
        MAP_ITER_THEN_LOOKUP,
        STORAGE_WRITE_OF_UNCHANGED_VALUE,
        LARGE_VALUE_DECODED_FOR_ONE_FIELD,
        PERSISTENT_WRITE_WITHOUT_TTL_EXTENSION,
        ADDRESS_EQUALITY_VIA_TO_STRING,
        ADDRESS_FROM_STRING_IN_LOOP,
        BYTES_INDEXED_READ_IN_LOOP,
        SORT_IN_LOOP,
        COLLECTION_LEN_FROM_STORAGE,
        CRYPTO_HASH_OF_LOOP_INVARIANT,
        STRING_TYPE_AS_STORAGE_KEY,
        SYMBOL_TO_STRING_IN_LOOP,
        AUTHS_READ_IN_LOOP,
        REPEATED_INSTANCE_WRITE_SAME_KEY,
        HOST_CONTAINER_CLONE_IN_LOOP,
        INCLUDE_BYTES_IN_CONTRACT,
        BYTES_COMPARISON_VIA_ALLOCVEC,
        FORMATTED_ASSERT_PAYLOAD,
        STRING_FROM_STR_IN_LOOP,
        VEC_REMOVE_FRONT_IN_LOOP,
        HARDCODED_NETWORK_ID,
        TOKEN_TRANSFER_IN_LOOP,
        HOST_CONTAINER_CONSTRUCTION_IN_LOOP,
        MAP_CONTAINS_KEY_BEFORE_GET,
        STORAGE_HAS_BEFORE_GET,
        STORAGE_READ_AFTER_WRITE_SAME_KEY,
        VEC_INDEX_IN_LOOP,
    ]
}

// ---------------------------------------------------------------------------
// Lint pass implementations restored from before 3e70958.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Per-DefId cache of `def_path_str` so that the expensive full-path
// formatting happens at most once per unique DefId instead of for every
// method-call expression the lints visit.
// ---------------------------------------------------------------------------

thread_local! {
    static DEF_PATH_CACHE: RefCell<HashMap<DefId, String>> = RefCell::new(HashMap::new());
}

pub(crate) fn cached_def_path_str(tcx: TyCtxt<'_>, def_id: DefId) -> String {
    DEF_PATH_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache
            .entry(def_id)
            .or_insert_with(|| tcx.def_path_str(def_id))
            .clone()
    })
}

/// Compares `def_id` against the canonical definition path `segments`.
/// The hot `def_path_str` call is cached per `DefId` so repeated checks on
/// the same type (e.g. `Env`, `Bytes`) avoid re-formatting the full path.
pub(crate) fn match_soroban_def_path(
    cx: &LateContext<'_>,
    def_id: DefId,
    segments: &[&str],
) -> bool {
    if segments.is_empty() {
        return false;
    }

    let full = cached_def_path_str(cx.tcx, def_id);
    let suffix = segments.join("::");
    if full == suffix {
        return true;
    }

    let full_parts: Vec<_> = full.split("::").collect();
    if full_parts.first() != segments.first() {
        return false;
    }
    if segments.len() == 1 {
        return true;
    }

    let mut matched = 1usize;
    for part in full_parts.iter().skip(1) {
        if *part == segments[matched] {
            matched += 1;
            if matched == segments.len() {
                return true;
            }
        }
    }

    false
}

/// Returns whether `expr_ty` is one of the requested Soroban ADT types.
///
/// References are peeled before inspecting the type so callers can use this
/// helper for both owned values and references to SDK wrapper types.
pub(crate) fn is_type_match<'tcx>(
    cx: &LateContext<'tcx>,
    expr_ty: Ty<'tcx>,
    target_paths: &[&[&str]],
) -> bool {
    let peeled_ty = expr_ty.peel_refs();

    if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
        target_paths
            .iter()
            .any(|path| match_soroban_def_path(cx, adt_def.did(), path))
    } else {
        false
    }
}

pub(crate) const SOROBAN_STORAGE_TYPES: &[&[&str]] = &[
    &["soroban_sdk", "storage", "Storage"],
    &["soroban_sdk", "storage", "Instance"],
    &["soroban_sdk", "storage", "Persistent"],
    &["soroban_sdk", "storage", "Temporary"],
];

/// Receiver types for [`UnnecessaryHostFunctionCall`].
///
/// Every row names a `pub` type in both SDKs pinned here (soroban-sdk
/// 26.1.1 and 28.0.0): `ledger::Ledger`, `crypto::Crypto`,
/// `crypto::bls12_381::Bls12_381`, `crypto::bn254::Bn254`, `prng::Prng`,
/// `events::Events`, `logs::Logs` (logs.rs:92; `Env::logs` returns it and
/// the `log!` macro expands to `$env.logs().add(...)`), and the three
/// `deploy::Deployer*` forms (deploy.rs:133/:351/:419). The former
/// `crypto::CryptoHazmat` row was dead: the type is declared
/// `pub(crate) struct CryptoHazmat` with a `pub(crate) fn new` in both
/// SDKs (crypto.rs:212/:214) and no public API returns it, so no user
/// expression can ever have that receiver type
/// (`Crypto::verify_secp256k1`/`secp256r1` route through it internally).
const SOROBAN_HOST_TYPES: &[&[&str]] = &[
    &["soroban_sdk", "ledger", "Ledger"],
    &["soroban_sdk", "crypto", "Crypto"],
    &["soroban_sdk", "crypto", "bls12_381", "Bls12_381"],
    &["soroban_sdk", "crypto", "bn254", "Bn254"],
    &["soroban_sdk", "prng", "Prng"],
    &["soroban_sdk", "events", "Events"],
    &["soroban_sdk", "logs", "Logs"],
    &["soroban_sdk", "deploy", "Deployer"],
    &["soroban_sdk", "deploy", "DeployerWithAddress"],
    &["soroban_sdk", "deploy", "DeployerWithAsset"],
];

/// Soroban collection types that support linear-time scanning operations.
const SOROBAN_COLLECTION_TYPES: &[&[&str]] = &[
    &["soroban_sdk", "vec", "Vec"],
    &["soroban_sdk", "map", "Map"],
];

const LINEAR_SCAN_METHODS: &[&str] = &[
    "contains",
    "first_index_of",
    "last_index_of",
    "binary_search",
    "contains_key",
];

/// Host calls that live directly on `Env` rather than on an accessor type, and
/// whose result is constant for the whole invocation.
///
/// The accessor methods themselves (`Env::ledger`, `Env::crypto`, ...) are not
/// listed: they only build a wrapper value, the metered work happens in the
/// method called on the wrapper. Argument-taking `Env` methods such as
/// `invoke_contract` or `authorize_as_current_contract` are also excluded
/// because their cost is inherent to what the loop is doing.
const SOROBAN_ENV_HOST_METHODS: &[&str] = &["current_contract_address"];

/// Soroban SDK container types. Growth-method calls (append, push_back, insert,
/// extend_from_array) on these inside a loop reallocate host-side state on
/// every iteration.
const SOROBAN_CONTAINER_TYPES: &[&[&str]] = &[
    &["soroban_sdk", "Bytes"],
    &["soroban_sdk", "Vec"],
    &["soroban_sdk", "Map"],
];

/// Methods on [`SOROBAN_CONTAINER_TYPES`] that grow the container's backing
/// buffer, typed per container so each method is only watched on the types
/// that define it.
const BYTES_APPEND_METHODS: &[(&[&str], &[&str])] = &[
    (
        SOROBAN_CONTAINER_TYPES[0],
        &[
            "append",
            "push_back",
            "insert",
            "extend_from_array",
            "extend_from_slice",
        ],
    ),
    (
        SOROBAN_CONTAINER_TYPES[1],
        &[
            "append",
            "push_back",
            "push_front",
            "insert",
            "extend_from_array",
            "extend_from_slice",
            "concat",
        ],
    ),
    (SOROBAN_CONTAINER_TYPES[2], &["insert"]),
];

pub(crate) fn matches_any_path<'tcx>(
    cx: &LateContext<'tcx>,
    def_id: DefId,
    paths: &[&[&str]],
) -> bool {
    paths
        .iter()
        .any(|segments| match_soroban_def_path(cx, def_id, segments))
}

/// Maximum call depth for inter-procedural analysis. Functions reachable
/// beyond this depth are not inspected; the analysis conservatively treats
/// them as not containing the target operation.
const MAX_CALL_DEPTH: u32 = 3;

/// Whether `def_id` (or a callee up to `depth_remaining` deep) performs a
/// Soroban storage/host operation matching `target_paths`.
///
/// # Conservative posture
///
/// External crates (`!def_id.is_local()`), opaque calls (trait methods,
/// function pointers, closures), cycle revisits, and exhausted depth all
/// return `false`. This errs on the side of **not** flagging, so a
/// cross-function lint never produces a false positive from incomplete
/// information.
fn callee_contains_soroban_op<'tcx>(
    cx: &LateContext<'tcx>,
    def_id: DefId,
    target_paths: &[&[&str]],
    depth_remaining: u32,
    visited: &mut Vec<DefId>,
) -> bool {
    // External crate — we can't walk soroban-sdk or std
    if !def_id.is_local() {
        return false;
    }
    // Already visited in this call chain (cycle / recursion)
    if visited.contains(&def_id) {
        return false;
    }
    // Depth bound exhausted
    if depth_remaining == 0 {
        return false;
    }

    visited.push(def_id);

    let Some(local_def_id) = def_id.as_local() else {
        return false;
    };
    let Some(body_id) = cx.tcx.hir_node_by_def_id(local_def_id).body_id() else {
        return false;
    };
    let body = cx.tcx.hir_body(body_id);
    let typeck = cx.tcx.typeck(local_def_id);

    let found = {
        let mut detector = CalleeStorageDetector {
            cx,
            typeck,
            target_paths,
            depth_remaining: depth_remaining - 1,
            visited,
            found: false,
        };
        detector.visit_expr(body.value);
        detector.found
    };

    visited.pop();
    found
}

/// Visitor that walks a callee body looking for direct storage/host method
/// calls or nested calls that transitively reach one.
struct CalleeStorageDetector<'a, 'tcx> {
    cx: &'a LateContext<'tcx>,
    typeck: &'tcx rustc_middle::ty::TypeckResults<'tcx>,
    target_paths: &'a [&'a [&'a str]],
    depth_remaining: u32,
    visited: &'a mut Vec<DefId>,
    found: bool,
}

impl<'a, 'tcx> Visitor<'tcx> for CalleeStorageDetector<'a, 'tcx> {
    /// Visits an expression, flagging method calls on storage/host types and
    /// recursive calls that transitively reach such operations.
    fn visit_expr(&mut self, expr: &'tcx hir::Expr<'tcx>) {
        if self.found {
            return;
        }

        match expr.kind {
            hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) => {
                let receiver_ty = self.typeck.expr_ty(receiver);
                let peeled_ty = receiver_ty.peel_refs();

                if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
                    let did = adt_def.did();
                    if matches_any_path(self.cx, did, self.target_paths)
                        || (match_soroban_def_path(self.cx, did, &["soroban_sdk", "Env"])
                            && path_segment.ident.name.as_str() == "storage")
                    {
                        self.found = true;
                        return;
                    }
                }
            }
            hir::ExprKind::Call(_callee, _args) => {
                // Check whether this nested call transitively reaches a
                // storage/host op.
                if let Some(callee_def_id) = self.typeck.type_dependent_def_id(expr.hir_id)
                    && callee_contains_soroban_op(
                        self.cx,
                        callee_def_id,
                        self.target_paths,
                        self.depth_remaining,
                        self.visited,
                    )
                {
                    self.found = true;
                    return;
                }
            }
            _ => {}
        }

        intravisit::walk_expr(self, expr);
    }
}

/// Collects the `HirId`s of every binding introduced inside the visited
/// subtree, e.g. the loop variable of a `for` loop or a per-iteration `let`.
#[derive(Default)]
struct BindingCollector {
    bindings: HirIdSet,
}

impl<'tcx> Visitor<'tcx> for BindingCollector {
    /// Records the `HirId` of any binding pattern encountered, then recurses
    /// into sub-patterns so nested bindings (e.g. `(a, b)`) are all captured.
    fn visit_pat(&mut self, pat: &'tcx hir::Pat<'tcx>) {
        if let hir::PatKind::Binding(_, hir_id, _, _) = pat.kind {
            self.bindings.insert(hir_id);
        }
        intravisit::walk_pat(self, pat);
    }
}

/// Collects the `HirId`s of every local read in the visited subtree.
#[derive(Default)]
struct LocalReadCollector {
    reads: HirIdSet,
}

impl<'tcx> Visitor<'tcx> for LocalReadCollector {
    /// Records the `HirId` of every resolved read of a local variable, i.e. a
    /// path expression that resolves to a `Res::Local`, then recurses into the
    /// rest of the expression tree.
    fn visit_expr(&mut self, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::Path(hir::QPath::Resolved(None, path)) = expr.kind
            && let hir::def::Res::Local(hir_id) = path.res
        {
            self.reads.insert(hir_id);
        }
        intravisit::walk_expr(self, expr);
    }
}

/// Whether `call` — receiver chain and arguments included — reads anything that
/// changes from iteration to iteration of `loop_expr`.
///
/// Such a call is doing real per-iteration work, so hoisting it out of the loop
/// would change behaviour and it must not be reported. The answer errs towards
/// "depends": when the mutation analysis cannot give a verdict, the call is
/// treated as loop-dependent and stays unreported.
///
/// Known gaps, all of which cause a call to be reported rather than skipped:
/// bindings and mutations inside a closure body nested in the loop are not
/// seen, and mutation through a raw pointer or interior mutability (`RefCell`,
/// `Cell`) is not tracked.
pub(crate) fn depends_on_loop_state<'tcx>(
    cx: &LateContext<'tcx>,
    loop_expr: &'tcx hir::Expr<'tcx>,
    call: &'tcx hir::Expr<'tcx>,
) -> bool {
    let Some(mutated) = mutated_variables(loop_expr, cx) else {
        return true;
    };

    let mut bound = BindingCollector::default();
    bound.visit_expr(loop_expr);

    let mut read = LocalReadCollector::default();
    read.visit_expr(call);

    // Issue #460: tighten invariance analysis.
    // If the storage argument uses any non-local function call or method call (other than the storage call itself),
    // we conservatively assume it might be variant.
    struct ImpureCollector {
        impure: bool,
    }
    impl<'tcx> rustc_hir::intravisit::Visitor<'tcx> for ImpureCollector {
        fn visit_expr(&mut self, ex: &'tcx hir::Expr<'tcx>) {
            match ex.kind {
                hir::ExprKind::Call(..) | hir::ExprKind::MethodCall(..) => {
                    self.impure = true;
                }
                _ => {}
            }
            rustc_hir::intravisit::walk_expr(self, ex);
        }
    }
    // We only check the arguments for impurity, because the call itself is a MethodCall.
    let mut impure = false;
    if let hir::ExprKind::MethodCall(_, _, args, _) = call.kind {
        for arg in args {
            let mut collector = ImpureCollector { impure: false };
            rustc_hir::intravisit::Visitor::visit_expr(&mut collector, arg);
            if collector.impure {
                impure = true;
                break;
            }
        }
    }

    impure
        || read
            .reads
            .iter()
            .any(|hir_id| bound.bindings.contains(hir_id) || mutated.contains(hir_id))
}

/// Whether `expr` sits directly inside a loop body, returning that loop.
///
/// A call inside a closure that the loop calls is not reported: the closure may
/// well be defined elsewhere, and the receiver is out of reach for the
/// loop-dependence analysis.
pub(crate) fn enclosing_loop<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx hir::Expr<'tcx>,
) -> Option<&'tcx hir::Expr<'tcx>> {
    let enclosing = get_enclosing_loop_or_multi_call_closure(cx, expr)?;
    matches!(enclosing.kind, hir::ExprKind::Loop(..)).then_some(enclosing)
}

fn enclosing_loop_or_closure<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx hir::Expr<'tcx>,
) -> Option<&'tcx hir::Expr<'tcx>> {
    let enclosing = get_enclosing_loop_or_multi_call_closure(cx, expr)?;
    matches!(
        enclosing.kind,
        hir::ExprKind::Loop(..) | hir::ExprKind::Closure(..)
    )
    .then_some(enclosing)
}

/// High-level cost category a lint belongs to. Surfaced by `cargo-cost-lint`
/// to group warnings in the `--report` output and to label `budget.toml`
/// rows under their category.
/// Concrete pass that fires [`SOROBAN_STORAGE_IN_LOOP`].
pub struct SorobanStorageInLoop;

rustc_session::impl_lint_pass!(SorobanStorageInLoop => [SOROBAN_STORAGE_IN_LOOP]);

/// Detection: for every `expr.kind == MethodCall`, peel references off the
/// receiver's type and look for one of [`SOROBAN_STORAGE_TYPES`], or for
/// `Env::storage()`, which is the documented entry point for custom
/// storage. A match is reported only when [`enclosing_loop`] returns
/// `Some`.
impl<'tcx> LateLintPass<'tcx> for SorobanStorageInLoop {
    /// Flags a method call whose receiver is a Soroban storage accessor (or
    /// `Env::storage`) when it sits inside a loop.
    ///
    /// Storage access is metered on every iteration, so performing it in a loop
    /// multiplies the cost. The receiver type is matched against
    /// [`SOROBAN_STORAGE_TYPES`]; the loop-or-closure check uses
    /// [`enclosing_loop_or_closure`]. No suggestion is offered because the fix
    /// (hoisting or batching) is context-specific, so only a help note is emitted.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        // --- Direct storage access in a loop ---
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind {
            let method_name = path_segment.ident.name.as_str();
            // Every metered terminal accessor in `SOROBAN_STORAGE_TYPES`:
            // the reads (`get`, `has`) and the read-modifying writes
            // (`set`, `update`, `try_update`, `remove`) — each of `update`,
            // `try_update` and `remove` pays a ledger read plus a ledger
            // write per call, exactly like `set`.
            //
            // `extend_ttl` and `extend_ttl_with_limits` are deliberately kept
            // OUT of this list: `extend_ttl_in_loop` owns those diagnostics,
            // so adding them here would double-report the same call.
            let is_terminal_storage_op = matches!(
                method_name,
                "get" | "has" | "set" | "update" | "try_update" | "remove"
            );
            let is_storage_access = is_terminal_storage_op
                && is_type_match(
                    cx,
                    cx.typeck_results().expr_ty(receiver),
                    SOROBAN_STORAGE_TYPES,
                );

            if is_storage_access && enclosing_loop_or_closure(cx, expr).is_some() {
                // Reads (`get`, `has`) and writes (`set`, `update`,
                // `try_update`, `remove`) deserve different advice: writes
                // can be buffered and flushed once after the loop, but a
                // loop-variant read cannot be accumulated — the user
                // typically needs to hoist a loop-invariant read or batch
                // where possible.
                let help = if matches!(method_name, "get" | "has") {
                    "if the read is loop-invariant, hoist it out of the loop; otherwise batch where possible"
                } else {
                    "move storage operations out of the loop or accumulate mutations in memory first"
                };
                span_lint_and_help(
                    cx,
                    SOROBAN_STORAGE_IN_LOOP,
                    expr.span,
                    "storage operation inside a loop",
                    None,
                    help,
                );
            }
        }

        // --- Inter-procedural: call that transitively reaches storage ---
        if let hir::ExprKind::Call(_callee, _args) = expr.kind
            && enclosing_loop_or_closure(cx, expr).is_some()
        {
            let mut visited: Vec<DefId> = Vec::new();
            if let Some(callee_def_id) = cx.typeck_results().type_dependent_def_id(expr.hir_id)
                && callee_contains_soroban_op(
                    cx,
                    callee_def_id,
                    SOROBAN_STORAGE_TYPES,
                    MAX_CALL_DEPTH,
                    &mut visited,
                )
            {
                span_lint_and_help(
                    cx,
                    SOROBAN_STORAGE_IN_LOOP,
                    expr.span,
                    "storage operation inside a loop (reached through function call)",
                    None,
                    "move storage operations out of the loop or accumulate mutations in memory first",
                );
            }
        }
    }
}

pub struct SorobanInefficientBytesConcat;

rustc_session::impl_lint_pass!(SorobanInefficientBytesConcat => [SOROBAN_INEFFICIENT_BYTES_CONCAT]);

impl<'tcx> LateLintPass<'tcx> for SorobanInefficientBytesConcat {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind {
            let method_name = path_segment.ident.name.as_str();
            // Only flag concatenation-related methods: push_back and append
            if method_name != "push_back" && method_name != "append" {
                return;
            }

            let receiver_ty = cx.typeck_results().expr_ty(receiver);
            let peeled_ty = receiver_ty.peel_refs();

            let is_bytes = if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
                let did = adt_def.did();
                match_soroban_def_path(cx, did, &["soroban_sdk", "Bytes"])
                    || match_soroban_def_path(cx, did, &["soroban_sdk", "bytes", "Bytes"])
            } else {
                false
            };

            if is_bytes
                && let Some(enclosing_expr) = get_enclosing_loop_or_multi_call_closure(cx, expr)
                && let hir::ExprKind::Loop(..) = enclosing_expr.kind
            {
                span_lint_and_help(
                    cx,
                    SOROBAN_INEFFICIENT_BYTES_CONCAT,
                    expr.span,
                    "inefficient Bytes concatenation inside a loop",
                    None,
                    "accumulate bytes in a Vec<u8> inside the loop and convert to Bytes once outside the loop via Bytes::from_slice",
                );
            }
        }
    }
}

/// Concrete pass that fires [`REDUNDANT_ENV_CLONE`].
pub struct RedundantEnvClone;

rustc_session::impl_lint_pass!(RedundantEnvClone => [REDUNDANT_ENV_CLONE]);

/// Detection: a clone of a `soroban_sdk::Env` is reported when the value being
/// copied is an owned `Env` that is not needed afterwards.
///
/// Three spellings name the same operation, and all three are reported:
///
/// * `env.clone()` — the method form.
/// * `Env::clone(&env)` — the type-qualified form of the trait method.
/// * `Clone::clone(&env)` — the qualified trait form.
///
/// No loop analysis is needed — the lint is purely structural.
impl<'tcx> LateLintPass<'tcx> for RedundantEnvClone {
    /// Flags a clone of a `soroban_sdk::Env`.
    ///
    /// `Env` is a cheap handle to the host and is almost always better passed
    /// by reference or value than cloned; the clone adds needless work.
    ///
    /// The cloned value may be reached through a local, through a field or
    /// through a reference target; only an *owned* `Env` is reported, because
    /// cloning a `&Env` legitimately produces the owned `Env` the caller
    /// asked for. A local that is still read after the clone is left alone as
    /// well: there the original and the copy are both live.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        let Some(subject) = env_clone_subject(cx, expr) else {
            return;
        };

        // Only `soroban_sdk::Env` is worth reporting.
        let subject_ty = cx.typeck_results().expr_ty(subject);
        let Some(adt_def) = ty_adt_def(subject_ty.peel_refs()) else {
            return;
        };
        if !match_soroban_def_path(cx, adt_def.did(), &["soroban_sdk", "Env"]) {
            return;
        }

        // Clone on &Env produces an owned Env from a reference — genuinely needed.
        let (_inner, ref_count, _) = peel_and_count_ty_refs(subject_ty);
        if ref_count > 0 {
            return;
        }

        // If the receiver is a local binding that is still used after
        // the clone, the original and the clone are both live — skip.
        if clone_subject_is_live_after(cx, subject, expr) {
            return;
        }

        span_lint_and_help(
            cx,
            REDUNDANT_ENV_CLONE,
            expr.span,
            "redundant clone on Env object",
            None,
            "pass Env by reference or value instead of cloning",
        );
    }
}

/// The expression whose `Env` value a clone expression duplicates.
///
/// * `env.clone()` — a method call; the receiver is the subject.
/// * `Env::clone(&env)` / `Clone::clone(&env)` — a call whose callee path
///   resolves to the `Clone` trait's `clone` method; the subject is the
///   borrowed argument, with the borrow peeled off.
///
/// Returns `None` for every other expression.
pub(crate) fn env_clone_subject<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx hir::Expr<'tcx>,
) -> Option<&'tcx hir::Expr<'tcx>> {
    match expr.kind {
        hir::ExprKind::MethodCall(path_segment, receiver, _args, _span)
            if path_segment.ident.name.as_str() == "clone" =>
        {
            Some(receiver)
        }
        hir::ExprKind::Call(callee, args) => {
            let hir::ExprKind::Path(qpath) = callee.kind else {
                return None;
            };
            if !is_clone_trait_method(cx, &qpath, callee.hir_id) {
                return None;
            }
            let [arg] = args else {
                return None;
            };
            // The shim takes `&self`, so the argument is a borrow of the value
            // that gets copied. Peel the borrow to reach the `Env` itself.
            Some(match arg.kind {
                hir::ExprKind::AddrOf(_, _, borrowed) => borrowed,
                _ => arg,
            })
        }
        _ => None,
    }
}

/// Whether the value a clone expression copies is still read afterwards.
///
/// A local that is read again after the clone keeps both the original and the
/// copy alive, so the copy buys nothing there. A subject that is not a local —
/// a field, say — is not consumed by the clone at all, so the copy is always
/// redundant.
///
/// The rule lives in one place so that the other "redundant clone" lints can
/// share the same last-use analysis instead of writing a second copy of it.
pub(crate) fn clone_subject_is_live_after<'tcx>(
    cx: &LateContext<'tcx>,
    subject: &'tcx hir::Expr<'tcx>,
    clone_expr: &'tcx hir::Expr<'tcx>,
) -> bool {
    subject
        .res_local_id()
        .is_some_and(|local_id| local_used_after_expr(cx, local_id, clone_expr))
}

/// Whether the callee of a call expression is the `Clone` trait's `clone`
/// method — the shim behind `env.clone()`, `Env::clone(&env)` and
/// `Clone::clone(&env)`.
///
/// The check runs on the resolved `DefId`, so a user-defined function that
/// merely happens to be called `clone` is not mistaken for the trait method.
/// The implementing type is deliberately not checked here: the caller
/// confirms that the value being copied is a `soroban_sdk::Env`.
fn is_clone_trait_method<'tcx>(
    cx: &LateContext<'tcx>,
    qpath: &hir::QPath<'tcx>,
    hir_id: HirId,
) -> bool {
    let Some(def_id) = cx.qpath_res(qpath, hir_id).opt_def_id() else {
        return false;
    };
    if cx.tcx.item_name(def_id) != sym::clone {
        return false;
    }
    let Some(parent) = def_id.assoc_fn_parent(cx) else {
        return false;
    };
    // `Clone::clone` written as a trait path resolves to the trait's own
    // method, whose parent is the `Clone` trait.
    if parent.is_diag_item(cx, sym::Clone) {
        return true;
    }
    // `Env::clone` resolves to the trait method's implementation, whose parent
    // is the `impl Clone for Env` block; the block's trait reference points
    // back at `Clone`.
    matches!(cx.tcx.def_kind(parent), DefKind::Impl { of_trait: true })
        && cx
            .tcx
            .impl_trait_ref(parent)
            .skip_binder()
            .def_id
            .is_diag_item(cx, sym::Clone)
}

/// Concrete pass that fires [`UNNECESSARY_HOST_FUNCTION_CALL`].
pub struct UnnecessaryHostFunctionCall;

rustc_session::impl_lint_pass!(UnnecessaryHostFunctionCall => [UNNECESSARY_HOST_FUNCTION_CALL]);

/// Concrete pass that fires [`HOST_IN_LOOP`].
pub struct HostInLoop;

rustc_session::impl_lint_pass!(HostInLoop => [HOST_IN_LOOP]);

/// Detection: for every `MethodCall`, peel the receiver's reference
/// layers. The call is reported iff:
///
/// 1. The receiver type resolves to one of [`SOROBAN_HOST_TYPES`] (the
///    sibling accessor types) or to `soroban_sdk::Env` whose matched
///    segment is in [`SOROBAN_ENV_HOST_METHODS`] (rare value-returning
///    methods on `Env` itself).
/// 2. [`enclosing_loop`] returns `Some`.
/// 3. [`depends_on_loop_state`] returns `false`, i.e. the call's inputs
///    are loop-invariant and the result could safely be cached outside
///    the loop.
impl<'tcx> LateLintPass<'tcx> for UnnecessaryHostFunctionCall {
    /// Flags a metered host call inside a loop whose result is invariant across
    /// iterations, so it could be computed once and reused.
    ///
    /// The receiver must resolve to one of [`SOROBAN_HOST_TYPES`], or the call
    /// must be one of the constant-result `Env` methods in
    /// [`SOROBAN_ENV_HOST_METHODS`]. The call is only reported when it is inside
    /// a loop ([`enclosing_loop`]) *and* does not read loop-varying state
    /// ([`depends_on_loop_state`]); the latter guard keeps calls whose inputs
    /// change each iteration from being flagged.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind {
            let is_host_function = if let Some(adt_def) =
                ty_adt_def(cx.typeck_results().expr_ty(receiver).peel_refs())
            {
                let did = adt_def.did();
                matches_any_path(cx, did, SOROBAN_HOST_TYPES)
                    || (match_soroban_def_path(cx, did, &["soroban_sdk", "Env"])
                        && SOROBAN_ENV_HOST_METHODS.contains(&path_segment.ident.name.as_str()))
            } else {
                false
            };

            if let Some(loop_expr) = enclosing_loop_or_closure(cx, expr)
                && is_host_function
                && !depends_on_loop_state(cx, loop_expr, expr)
            {
                span_lint_and_help(
                    cx,
                    UNNECESSARY_HOST_FUNCTION_CALL,
                    expr.span,
                    "unnecessary host function call inside loop",
                    None,
                    "cache the result outside the loop when the call is loop-invariant",
                );
            }
        }
    }
}

/// Detection: for every `MethodCall`, peel references off the receiver
/// and check whether the underlying ADT resolves to `host::Host`. A match
/// is reported only when [`enclosing_loop`] returns `Some`. The check is
/// intentionally narrower than [`UNNECESSARY_HOST_FUNCTION_CALL`] so the
/// two diagnostics do not overlap when both triggers are present.
impl<'tcx> LateLintPass<'tcx> for HostInLoop {
    /// Flags any method call whose receiver is a `host::Host` object inside a
    /// loop.
    ///
    /// Unlike [`UnnecessaryHostFunctionCall`], this pass does not attempt a
    /// loop-invariance analysis: any `Host` use in a loop is surfaced with a
    /// help note suggesting the call be moved out where possible.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(_path_segment, receiver, _args, _span) = expr.kind {
            let is_host = if let Some(adt_def) =
                ty_adt_def(cx.typeck_results().expr_ty(receiver).peel_refs())
            {
                match_soroban_def_path(cx, adt_def.did(), &["soroban_env_host", "Host"])
            } else {
                false
            };

            if is_host && enclosing_loop(cx, expr).is_some() {
                span_lint_and_help(
                    cx,
                    HOST_IN_LOOP,
                    expr.span,
                    "use of Host object inside a loop",
                    None,
                    "consider moving the Host usage outside the loop if possible",
                );
            }
        }
    }
}

pub struct UnnecessaryStringToBytes;

rustc_session::impl_lint_pass!(UnnecessaryStringToBytes => [UNNECESSARY_STRING_TO_BYTES]);

impl<'tcx> LateLintPass<'tcx> for UnnecessaryStringToBytes {
    /// Flags `.to_bytes()` calls on `soroban_sdk::String` values.
    ///
    /// Converting a `String` to `Bytes` is a metered host operation.  In
    /// many contexts the `String` can be used directly where `Bytes` is
    /// accepted, or a `Bytes` value can be constructed from the same data
    /// without the conversion overhead.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind
            && path_segment.ident.name.as_str() == "to_bytes"
        {
            let receiver_ty = cx.typeck_results().expr_ty(receiver);
            let peeled_ty = receiver_ty.peel_refs();

            let is_string = if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
                match_soroban_def_path(cx, adt_def.did(), &["soroban_sdk", "String"])
            } else {
                false
            };

            if is_string {
                span_lint_and_help(
                    cx,
                    UNNECESSARY_STRING_TO_BYTES,
                    expr.span,
                    "unnecessary String to Bytes conversion",
                    None,
                    "use the String directly where Bytes is accepted, or construct Bytes directly instead",
                );
            }
        }
    }
}

pub struct ContractCallInLoop;

rustc_session::impl_lint_pass!(ContractCallInLoop => [CONTRACT_CALL_IN_LOOP]);

impl<'tcx> LateLintPass<'tcx> for ContractCallInLoop {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind
            && (path_segment.ident.name.as_str() == "invoke_contract"
                || path_segment.ident.name.as_str() == "try_invoke_contract")
        {
            let receiver_ty = cx.typeck_results().expr_ty(receiver);
            let peeled_ty = receiver_ty.peel_refs();

            let is_env = if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
                match_soroban_def_path(cx, adt_def.did(), &["soroban_sdk", "Env"])
            } else {
                false
            };

            if is_env && enclosing_loop(cx, expr).is_some() {
                span_lint_and_help(
                    cx,
                    CONTRACT_CALL_IN_LOOP,
                    expr.span,
                    "cross-contract call inside a loop",
                    None,
                    "add a bulk endpoint on the callee contract, or hoist this call out of the loop if its result is invariant across iterations",
                );
            }
        }
    }
}

/// Concrete pass that fires [`SYMBOL_NEW_FOR_SHORT_LITERAL`].
pub struct SymbolNewForShortLiteral;

rustc_session::impl_lint_pass!(SymbolNewForShortLiteral => [SYMBOL_NEW_FOR_SHORT_LITERAL]);

/// Detection: find every `Call` whose callee resolves to
/// `soroban_sdk::Symbol::new` and whose second argument is a string
/// literal. The literal is accepted iff [`is_valid_short_symbol`] returns
/// `true`. When the source snippet for the literal is available, a
/// machine-applicable `symbol_short!(literal)` suggestion is emitted;
/// otherwise only the help message is shown.
impl<'tcx> LateLintPass<'tcx> for SymbolNewForShortLiteral {
    /// Flags `Symbol::new(&env, "literal")` when the literal is short enough to
    /// build at compile time with the `symbol_short!` macro.
    ///
    /// `Symbol::new` constructs the symbol at runtime, which is metered;
    /// `symbol_short!` produces it as a compile-time constant instead. The pass
    /// recognizes a two-argument call to `soroban_sdk::Symbol::new` whose second
    /// argument is a string literal accepted by [`is_valid_short_symbol`]. When
    /// the argument snippet is available it emits a machine-applicable
    /// suggestion; otherwise it falls back to a help note.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        // Check for Symbol::new(&env, "literal") calls
        if let hir::ExprKind::Call(callee, args) = expr.kind
            && args.len() == 2
            && let hir::ExprKind::Path(ref qpath) = callee.kind
            && let Some(def_id) = cx.qpath_res(qpath, callee.hir_id).opt_def_id()
            && match_soroban_def_path(cx, def_id, &["soroban_sdk", "Symbol", "new"])
        {
            // Check if the second argument is a string literal
            if let hir::ExprKind::Lit(lit) = args[1].kind
                && let LitKind::Str(symbol, _) = lit.node
            {
                let symbol_str = symbol.as_str();
                if is_valid_short_symbol(symbol_str) {
                    // Check if there's a valid suggestion
                    if let Some(snippet) = snippet_opt(cx, args[1].span) {
                        let suggestion = format!("symbol_short!({})", snippet);
                        span_lint_and_sugg(
                            cx,
                            SYMBOL_NEW_FOR_SHORT_LITERAL,
                            expr.span,
                            "Symbol::new called with a short literal that could use symbol_short! macro",
                            "use symbol_short! macro for compile-time symbol creation",
                            suggestion,
                            Applicability::MachineApplicable,
                        );
                    } else {
                        span_lint_and_help(
                            cx,
                            SYMBOL_NEW_FOR_SHORT_LITERAL,
                            expr.span,
                            "Symbol::new called with a short literal that could use symbol_short! macro",
                            None,
                            "use symbol_short! macro for compile-time symbol creation",
                        );
                    }
                }
            }
        }
    }
}

/// Concrete pass that fires [`BYTES_APPEND_IN_LOOP`].
pub struct BytesAppendInLoop;

rustc_session::impl_lint_pass!(BytesAppendInLoop => [BYTES_APPEND_IN_LOOP]);

/// Detection: for every `MethodCall`, check if the receiver ADT matches a container
/// in [`BYTES_APPEND_METHODS`] and the method is one of its associated growth methods.
/// A match is reported only when [`enclosing_loop`] returns `Some`. We deliberately do **not**
/// attempt to detect whether the loop could be batched — that reasoning
/// is runtime-dependent and would inflate the false-positive rate.
impl<'tcx> LateLintPass<'tcx> for BytesAppendInLoop {
    /// Flags a growth-method call on a container type inside a loop.
    ///
    /// The receiver type is matched against [`SOROBAN_CONTAINER_TYPES`] and
    /// the method name against the methods defined in [`BYTES_APPEND_METHODS`].
    /// Only syntactic loops are considered; multi-call closures are not flagged here.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind {
            let method_name = path_segment.ident.name.as_str();

            let is_container_growth = if let Some(adt_def) =
                ty_adt_def(cx.typeck_results().expr_ty(receiver).peel_refs())
            {
                BYTES_APPEND_METHODS.iter().any(|(container, methods)| {
                    methods.contains(&method_name)
                        && match_soroban_def_path(cx, adt_def.did(), container)
                })
            } else {
                false
            };

            if is_container_growth && enclosing_loop(cx, expr).is_some() {
                span_lint_and_help(
                    cx,
                    BYTES_APPEND_IN_LOOP,
                    expr.span,
                    "repeatedly growing SDK container inside a loop",
                    None,
                    "accumulate values in native Rust collections first, then batch host \
                     operations or convert to SDK containers once after the loop; \
                     pre-size where practical",
                );
            }
        }
    }
}

/// Check if a string is a valid short symbol (<= 9 chars, only a-zA-Z0-9_)
fn is_valid_short_symbol(symbol_str: &str) -> bool {
    if symbol_str.len() > 9 || symbol_str.is_empty() {
        return false;
    }
    symbol_str
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Late pass backing [`INEFFICIENT_BYTES_CONCAT`].
///
/// Flags `Bytes + Bytes` (or mixed `Bytes + T`) expressions inside a loop.
/// Each concatenation copies the entire left-hand buffer on the host side,
/// producing O(n²) cost when repeated iteratively.
pub struct InefficientBytesConcat;

rustc_session::impl_lint_pass!(InefficientBytesConcat => [INEFFICIENT_BYTES_CONCAT]);

impl<'tcx> LateLintPass<'tcx> for InefficientBytesConcat {
    /// Visits binary `+` expressions and checks whether at least one
    /// operand is a `soroban_sdk::Bytes` type and the expression sits
    /// inside a loop.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::Binary(op, lhs, rhs) = &expr.kind
            && let hir::BinOpKind::Add = op.node
        {
            let lhs_ty = cx.typeck_results().expr_ty(lhs);
            let rhs_ty = cx.typeck_results().expr_ty(rhs);
            let is_bytes = is_bytes_type(cx, lhs_ty) || is_bytes_type(cx, rhs_ty);
            let is_in_loop = enclosing_loop(cx, expr).is_some();
            if is_bytes && is_in_loop {
                span_lint_and_help(
                    cx,
                    INEFFICIENT_BYTES_CONCAT,
                    expr.span,
                    "inefficient bytes concatenation in a loop",
                    None,
                    "use a Vec<u8> buffer to accumulate bytes and convert to Bytes after the loop",
                );
            }
        }
    }
}

fn is_bytes_type<'tcx>(cx: &LateContext<'tcx>, ty: rustc_middle::ty::Ty<'tcx>) -> bool {
    let peeled = ty.peel_refs();
    if let Some(adt_def) = ty_adt_def(peeled) {
        match_soroban_def_path(cx, adt_def.did(), &["soroban_sdk", "Bytes"])
            || match_soroban_def_path(cx, adt_def.did(), &["soroban_sdk", "bytes", "Bytes"])
    } else {
        false
    }
}

/// Extracts the `AdtDef` from a `Ty`, without peeling references.
pub(crate) fn ty_adt_def<'tcx>(
    ty: rustc_middle::ty::Ty<'tcx>,
) -> Option<rustc_middle::ty::AdtDef<'tcx>> {
    if let rustc_middle::ty::Adt(adt_def, _) = ty.kind() {
        Some(*adt_def)
    } else {
        None
    }
}

/// Late pass backing [`MAP_INSERT_IN_LOOP`].
///
/// Flags `Map::insert` calls inside a loop.  Repeated inserts to a Soroban
/// `Map` trigger host-side reallocation on each call; accumulating
/// mutations in a native `HashMap` and writing once after the loop is
/// cheaper.
pub struct MapInsertInLoop;

rustc_session::impl_lint_pass!(MapInsertInLoop => [MAP_INSERT_IN_LOOP]);

impl<'tcx> LateLintPass<'tcx> for MapInsertInLoop {
    /// Flags a `.set()` or `.insert()` method call whose receiver is a
    /// `soroban_sdk::Map` (or `Vec::insert`) when it appears inside a syntactic loop.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = &expr.kind {
            let method_name = path_segment.ident.name.as_str();
            let is_matched = if let Some(adt_def) =
                ty_adt_def(cx.typeck_results().expr_ty(receiver).peel_refs())
            {
                match method_name {
                    "set" => matches_any_path(
                        cx,
                        adt_def.did(),
                        &[&["soroban_sdk", "map", "Map"], &["soroban_sdk", "Map"]],
                    ),
                    "insert" => matches_any_path(
                        cx,
                        adt_def.did(),
                        &[
                            &["soroban_sdk", "map", "Map"],
                            &["soroban_sdk", "Map"],
                            &["soroban_sdk", "vec", "Vec"],
                            &["soroban_sdk", "Vec"],
                        ],
                    ),
                    _ => false,
                }
            } else {
                false
            };

            if is_matched && enclosing_loop(cx, expr).is_some() {
                span_lint_and_help(
                    cx,
                    MAP_INSERT_IN_LOOP,
                    expr.span,
                    "Map::insert inside a loop is expensive",
                    None,
                    "accumulate mutations in memory first and write once after the loop",
                );
            }
        }
    }
}

// =======================================================================
// signature_verification_in_loop — Lint
// =======================================================================

/// Signature-verification and public-key-recovery methods on the `Crypto`
/// accessor. Each of these performs a full elliptic-curve check — one of the
/// most CPU-expensive host functions available — so unlike a cheap, constant
/// host call this cost cannot be hoisted out of the loop: every iteration
/// verifies a different signature. Repeating it per iteration is a
/// structural sign that signatures are being checked one at a time instead
/// of via a scheme that supports batch or aggregate verification.
const SIGNATURE_VERIFICATION_METHODS: &[&str] =
    &["ed25519_verify", "secp256k1_recover", "secp256r1_verify"];

/// Late pass backing [`SIGNATURE_VERIFICATION_IN_LOOP`].
///
/// Flags signature-verification and public-key-recovery calls
/// (`ed25519_verify`, `secp256k1_recover`, `secp256r1_verify`) on the
/// `Crypto` accessor when they appear inside a loop.  Each call performs a
/// full elliptic-curve check — among the most expensive host functions —
/// so per-iteration verification is a structural sign that batch or
/// aggregate verification should be considered.
pub struct SignatureVerificationInLoop;

rustc_session::impl_lint_pass!(SignatureVerificationInLoop => [SIGNATURE_VERIFICATION_IN_LOOP]);

impl<'tcx> LateLintPass<'tcx> for SignatureVerificationInLoop {
    /// Flags a method call matching [`SIGNATURE_VERIFICATION_METHODS`] on a
    /// `soroban_sdk::crypto::Crypto` or `CryptoHazmat` receiver inside a
    /// syntactic loop.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind
            && SIGNATURE_VERIFICATION_METHODS.contains(&path_segment.ident.name.as_str())
        {
            let receiver_ty = cx.typeck_results().expr_ty(receiver);
            let peeled_ty = receiver_ty.peel_refs();

            let is_crypto = if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
                let did = adt_def.did();
                match_soroban_def_path(cx, did, &["soroban_sdk", "crypto", "Crypto"])
                    || match_soroban_def_path(cx, did, &["soroban_sdk", "crypto", "CryptoHazmat"])
            } else {
                false
            };

            if is_crypto && enclosing_loop(cx, expr).is_some() {
                span_lint_and_help(
                    cx,
                    SIGNATURE_VERIFICATION_IN_LOOP,
                    expr.span,
                    "signature verification inside a loop",
                    None,
                    "each call re-runs an expensive elliptic-curve check; consider a signature \
                     scheme that supports batch or aggregate verification, or move per-item \
                     auth to the callee via a bulk entrypoint",
                );
            }
        }
    }
}

// =======================================================================
// crypto_hash_of_constant — Lint
// =======================================================================

/// Cryptographic hash methods on the `Crypto` accessor whose input is a
/// compile-time constant. Hashing a fixed domain-separation tag, a fixed
/// prefix, or a constant salt re-runs an expensive, metered host hash on
/// every invocation to recompute a digest that never changes between runs,
/// so the value could be precomputed once and embedded.
const CRYPTO_HASH_METHODS: &[&str] = &["sha256", "keccak256"];

/// Late pass backing [`CRYPTO_HASH_OF_CONSTANT`].
///
/// Flags `Crypto::sha256` / `Crypto::keccak256` calls whose single argument is
/// a literal or `const` item. Such a call pays the full metered host-hash cost
/// to recompute a digest that is fixed at compile time; the digest can be
/// precomputed once and embedded as a constant instead. This is a sibling of
/// [`SIGNATURE_VERIFICATION_IN_LOOP`]: that lint catches expensive crypto scaled
/// by iteration count, this one catches expensive crypto that should not have
/// run at all.
pub struct CryptoHashOfConstant;

rustc_session::impl_lint_pass!(CryptoHashOfConstant => [CRYPTO_HASH_OF_CONSTANT]);

impl<'tcx> LateLintPass<'tcx> for CryptoHashOfConstant {
    /// Flags a hash call on a `soroban_sdk::crypto::Crypto` receiver when its
    /// argument is a literal or `const` item ([`is_const_expr`]).
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, args, _span) = expr.kind
            && CRYPTO_HASH_METHODS.contains(&path_segment.ident.name.as_str())
        {
            let receiver_ty = cx.typeck_results().expr_ty(receiver);
            let peeled_ty = receiver_ty.peel_refs();

            let is_crypto = if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
                let did = adt_def.did();
                match_soroban_def_path(cx, did, &["soroban_sdk", "crypto", "Crypto"])
            } else {
                false
            };

            if is_crypto
                && let Some(arg) = args.first()
                && is_const_expr(arg)
            {
                span_lint_and_help(
                    cx,
                    CRYPTO_HASH_OF_CONSTANT,
                    expr.span,
                    "cryptographic hash of a compile-time constant value",
                    None,
                    "precompute the digest once and embed it as a constant; the input does \
                     not change between invocations, so re-hashing it is pure waste",
                );
            }
        }
    }
}

/// Late pass backing [`STORAGE_KEY_CONSTRUCTION_IN_LOOP`].
///
/// Flags `Symbol::new(&env, key)` calls inside a loop body when the key
/// argument is loop-invariant.  Each `Symbol::new` allocates through the
/// host; hoisting the construction before the loop avoids repeated
/// allocations.
pub struct StorageKeyConstructionInLoop;

rustc_session::impl_lint_pass!(StorageKeyConstructionInLoop => [STORAGE_KEY_CONSTRUCTION_IN_LOOP]);

impl<'tcx> LateLintPass<'tcx> for StorageKeyConstructionInLoop {
    /// Flags `Symbol::new(&env, ...)` calls inside a loop body when the key
    /// does not depend on the loop variable.
    ///
    /// `Symbol::new` allocates through the host on every call. When the key
    /// is loop-invariant, constructing it once before the loop and reusing
    /// the result avoids repeated host allocations.
    ///
    /// Key construction that depends on the loop variable is not flagged:
    /// that is genuine per-iteration work and hoisting would change behaviour.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        // Match `Symbol::new(&env, key)` calls — a two-argument call whose
        // callee resolves to `soroban_sdk::Symbol::new`.
        if let hir::ExprKind::Call(callee, args) = expr.kind
            && args.len() == 2
            && let hir::ExprKind::Path(ref qpath) = callee.kind
            && let Some(def_id) = cx.qpath_res(qpath, callee.hir_id).opt_def_id()
            && match_soroban_def_path(cx, def_id, &["soroban_sdk", "Symbol", "new"])
        {
            // Only fire inside a syntactic loop body.
            if let Some(loop_expr) = enclosing_loop(cx, expr) {
                // Only fire when the key does NOT depend on the loop state.
                // A key that reads the loop variable (e.g. `Symbol::new(&env,
                // &format!("key_{}", i))`) is genuine per-iteration work.
                if !depends_on_loop_state(cx, loop_expr, expr) {
                    span_lint_and_help(
                        cx,
                        STORAGE_KEY_CONSTRUCTION_IN_LOOP,
                        expr.span,
                        "storage key constructed inside a loop body",
                        None,
                        "hoist the key construction outside the loop to avoid repeated host allocations",
                    );
                }
            }
        }
    }
}

/// Late pass backing [`VEC_WHERE_SLICE_COULD_BE_USED`].
///
/// Flags by-value `soroban_sdk::Vec` function parameters where a native
/// Rust slice (`&[T]`) would suffice.  Passing a host-backed `Vec` by value
/// incurs metered copying on every call; a slice reference avoids the
/// overhead when the parameter is only read, not mutated.
pub struct VecWhereSliceCouldBeUsed;

rustc_session::impl_lint_pass!(VecWhereSliceCouldBeUsed => [VEC_WHERE_SLICE_COULD_BE_USED]);

impl<'tcx> LateLintPass<'tcx> for VecWhereSliceCouldBeUsed {
    /// Inspects each function parameter and emits a diagnostic when the
    /// parameter is a by-value `soroban_sdk::Vec` that is never mutated in
    /// the function body.
    fn check_fn(
        &mut self,
        cx: &LateContext<'tcx>,
        _: rustc_hir::intravisit::FnKind<'tcx>,
        _: &'tcx hir::FnDecl<'tcx>,
        body: &'tcx hir::Body<'tcx>,
        _: rustc_span::Span,
        _: rustc_hir::def_id::LocalDefId,
    ) {
        let mutated = mutated_variables(body.value, cx);

        for param in body.params {
            if let hir::PatKind::Binding(_, hir_id, _ident, _) = param.pat.kind {
                // The parameter type as seen by the type checker.
                let ty = cx.typeck_results().node_type(param.hir_id);
                let peeled = ty.peel_refs();

                // Only flag by-value parameters (not &Vec or &mut Vec).
                if peeled != ty {
                    continue;
                }

                let is_soroban_vec = if let rustc_middle::ty::Adt(adt_def, _) = peeled.kind() {
                    match_soroban_def_path(cx, adt_def.did(), &["soroban_sdk", "Vec"])
                } else {
                    false
                };

                if !is_soroban_vec {
                    continue;
                }

                // If the Vec is mutated anywhere in the function body, it
                // genuinely needs ownership — skip.
                if let Some(ref mutated) = mutated
                    && mutated.contains(&hir_id)
                {
                    continue;
                }

                // Known gap: `mutated_variables` tracks explicit mutations
                // (e.g. `push_back`) but not moves (passing the Vec to
                // another function by value, or returning it). A function
                // that moves the Vec elsewhere genuinely consumes it and
                // should not be flagged, but today it will be. This is
                // acceptable for an initial implementation — the same
                // trade-off exists in other lints in this repository.
                span_lint_and_help(
                    cx,
                    VEC_WHERE_SLICE_COULD_BE_USED,
                    param.span,
                    "soroban_sdk::Vec parameter could be replaced with a native Rust slice",
                    None,
                    "consider using native Rust types (e.g. `&[T]`) instead of \
                     `soroban_sdk::Vec` for read-only access to reduce host-side operations",
                );
            }
        }
    }
}

pub struct ExtendTtlInLoop;

rustc_session::impl_lint_pass!(ExtendTtlInLoop => [EXTEND_TTL_IN_LOOP]);

impl<'tcx> LateLintPass<'tcx> for ExtendTtlInLoop {
    /// Flags a call to `extend_ttl` or `extend_ttl_with_limits` on instance,
    /// persistent, or temporary storage when the call site sits directly
    /// inside a loop body.
    ///
    /// Each `extend_ttl`/`extend_ttl_with_limits` call is its own metered
    /// host call that *also* writes ledger state (a rent payment — see
    /// `docs/cost_rationale.md`, "Ledger Space Rent"), so issuing one per
    /// iteration multiplies both costs by the iteration count.
    ///
    /// This is deliberately narrower than [`SOROBAN_STORAGE_IN_LOOP`]'s
    /// direct in-loop check: that pass only treats `get`/`has`/`set` as a
    /// storage access before checking the loop, so neither `extend_ttl` nor
    /// `extend_ttl_with_limits` reaches it and there is no risk of
    /// double-reporting the same call. This lint owns the
    /// `extend_ttl`/`extend_ttl_with_limits`-in-loop diagnostic.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind
            && matches!(
                path_segment.ident.name.as_str(),
                "extend_ttl" | "extend_ttl_with_limits"
            )
        {
            let receiver_ty = cx.typeck_results().expr_ty(receiver);
            let peeled_ty = receiver_ty.peel_refs();

            let is_storage = if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
                matches_any_path(cx, adt_def.did(), SOROBAN_STORAGE_TYPES)
            } else {
                false
            };

            if is_storage && enclosing_loop(cx, expr).is_some() {
                span_lint_and_help(
                    cx,
                    EXTEND_TTL_IN_LOOP,
                    expr.span,
                    "extend_ttl called inside a loop",
                    None,
                    "each extend_ttl/extend_ttl_with_limits call is a separate metered host \
                     call that also writes ledger state, so calling it once per iteration \
                     multiplies both costs by the iteration count; batch the extension by \
                     collecting the keys/entries first and making a single extension call \
                     after the loop (if the entries share one keyed accessor, e.g. multiple \
                     keys under Persistent), or extend once with a threshold sized generously \
                     enough to cover the whole batch instead of refreshing per-entry \
                     per-iteration; the unkeyed Instance::extend_ttl_with_limits form takes \
                     threshold arguments rather than a key, so prefer a single generous \
                     extension there",
                );
            }
        }
    }
}

pub struct LinearScanInLoop;

rustc_session::impl_lint_pass!(LinearScanInLoop => [LINEAR_SCAN_IN_LOOP]);

impl<'tcx> LateLintPass<'tcx> for LinearScanInLoop {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _span) = expr.kind {
            let method_name = path_segment.ident.name.as_str();
            if !LINEAR_SCAN_METHODS.contains(&method_name) {
                return;
            }

            let receiver_ty = cx.typeck_results().expr_ty(receiver);
            let peeled_ty = receiver_ty.peel_refs();

            let is_collection = if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind() {
                let did = adt_def.did();
                match method_name {
                    "contains" | "first_index_of" | "last_index_of" | "binary_search" => {
                        matches_any_path(
                            cx,
                            did,
                            &[&["soroban_sdk", "vec", "Vec"], &["soroban_sdk", "Vec"]],
                        )
                    }
                    "contains_key" => matches_any_path(
                        cx,
                        did,
                        &[&["soroban_sdk", "map", "Map"], &["soroban_sdk", "Map"]],
                    ),
                    _ => false,
                }
            } else {
                false
            };

            if is_collection
                && let Some(loop_expr) = enclosing_loop(cx, expr)
                && !depends_on_loop_state(cx, loop_expr, expr)
            {
                span_lint_and_help(
                    cx,
                    LINEAR_SCAN_IN_LOOP,
                    expr.span,
                    "linear scan on collection inside a loop — O(n²) cost",
                    None,
                    "consider building a Map lookup outside the loop for O(1) access",
                );
            }
        }
    }
}

pub struct PersistentReadWithoutTtlExtension;

rustc_session::impl_lint_pass!(PersistentReadWithoutTtlExtension => [PERSISTENT_READ_WITHOUT_TTL_EXTENSION]);

struct PersistentReadVisitor<'a, 'tcx> {
    cx: &'a LateContext<'tcx>,
    reads: Vec<&'tcx hir::Expr<'tcx>>,
    extend_ttl_found: bool,
}

impl<'tcx> Visitor<'tcx> for PersistentReadVisitor<'_, 'tcx> {
    fn visit_expr(&mut self, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, _args, _) = expr.kind {
            let method_name = path_segment.ident.name.as_str();
            let receiver_ty = self.cx.typeck_results().expr_ty(receiver);
            let peeled_ty = receiver_ty.peel_refs();

            if let rustc_middle::ty::Adt(adt_def, _) = peeled_ty.kind()
                && match_soroban_def_path(
                    self.cx,
                    adt_def.did(),
                    &["soroban_sdk", "storage", "Persistent"],
                )
            {
                match method_name {
                    "get" | "has" => {
                        self.reads.push(expr);
                    }
                    "extend_ttl" => {
                        self.extend_ttl_found = true;
                    }
                    _ => {}
                }
            }
        }
        intravisit::walk_expr(self, expr);
    }
}

impl<'tcx> LateLintPass<'tcx> for PersistentReadWithoutTtlExtension {
    fn check_fn(
        &mut self,
        cx: &LateContext<'tcx>,
        _kind: intravisit::FnKind<'tcx>,
        _decl: &'tcx hir::FnDecl<'tcx>,
        body: &'tcx hir::Body<'tcx>,
        _span: rustc_span::Span,
        _hir_id: rustc_hir::def_id::LocalDefId,
    ) {
        let mut visitor = PersistentReadVisitor {
            cx,
            reads: Vec::new(),
            extend_ttl_found: false,
        };
        visitor.visit_body(body);

        if visitor.extend_ttl_found || visitor.reads.is_empty() {
            return;
        }

        for read_expr in &visitor.reads {
            span_lint_and_help(
                cx,
                PERSISTENT_READ_WITHOUT_TTL_EXTENSION,
                read_expr.span,
                "persistent storage read without TTL extension — archival cost cliff",
                None,
                "after reading from persistent storage, call extend_ttl on the same key to avoid paying archival cost on subsequent access",
            );
        }
    }
}

/// Late pass backing [`INSTANCE_STORAGE_FOR_UNBOUNDED_DATA`].
pub struct InstanceStorageForUnboundedData;

rustc_session::impl_lint_pass!(InstanceStorageForUnboundedData => [INSTANCE_STORAGE_FOR_UNBOUNDED_DATA]);

impl<'tcx> LateLintPass<'tcx> for InstanceStorageForUnboundedData {
    /// Flags `env.storage().instance().set(&key, &value)` where `value`'s own
    /// type is directly one of the Soroban SDK's unbounded container types
    /// ([`SOROBAN_CONTAINER_TYPES`]: `Vec`, `Map`, `Bytes`).
    ///
    /// Instance storage is loaded and rewritten as a single blob on every
    /// contract invocation, so a growing collection stored there is paid for
    /// by every call, not just the calls that touch it.
    ///
    /// # Where the bounded/unbounded line is drawn
    ///
    /// Only the terminal `set` op is matched (same rationale as
    /// [`SorobanStorageInLoop`]: matching the intermediate accessor calls too
    /// would produce multiple stacked warnings on one chained expression).
    /// The receiver must resolve to `soroban_sdk::storage::Instance`
    /// specifically — `Persistent`/`Temporary` are per-entry stores where an
    /// unbounded value is the expected, correct shape, so they are out of
    /// scope for this lint.
    ///
    /// The written value's type must resolve *directly* via ADT to `Vec`,
    /// `Map`, or `Bytes` — this intentionally excludes scalars, `Address`,
    /// fixed-size arrays, and plain "configuration" structs (even ones that
    /// happen to embed a `Vec`/`Map`/`Bytes` field), since determining
    /// whether a nested field is unbounded requires whole-program reasoning
    /// this lint deliberately does not attempt. A value that is itself an SDK
    /// collection type is unambiguously unbounded; nested cases are left
    /// unflagged to keep false positives at zero.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(path_segment, receiver, args, _span) = expr.kind {
            if path_segment.ident.name.as_str() != "set" || args.len() < 2 {
                return;
            }

            let is_instance_storage = if let rustc_middle::ty::Adt(adt_def, _) =
                cx.typeck_results().expr_ty(receiver).peel_refs().kind()
            {
                match_soroban_def_path(cx, adt_def.did(), &["soroban_sdk", "storage", "Instance"])
            } else {
                false
            };

            if !is_instance_storage {
                return;
            }

            let value_expr = &args[1];
            let is_unbounded_container = if let rustc_middle::ty::Adt(adt_def, _) =
                cx.typeck_results().expr_ty(value_expr).peel_refs().kind()
            {
                matches_any_path(cx, adt_def.did(), SOROBAN_CONTAINER_TYPES)
            } else {
                false
            };

            if is_unbounded_container {
                span_lint_and_help(
                    cx,
                    INSTANCE_STORAGE_FOR_UNBOUNDED_DATA,
                    expr.span,
                    "unbounded collection written to instance storage",
                    None,
                    "instance storage is read and rewritten as a single blob on every \
                     invocation of the contract, not just calls that touch this field, so a \
                     growing Vec/Map/Bytes here means every future call pays for the whole \
                     collection's current size and the fee climbs unnoticed across the \
                     contract's life without showing up in any single-call test; persistent \
                     storage, keyed per entry, is the structurally correct shape for unbounded \
                     data",
                );
            }
        }
    }
}

// =======================================================================
// formatted_panic_payload — Lint
// =======================================================================

/// Populates a shared [`FormatArgsStorage`] with the AST-level `format_args!`
/// nodes produced during macro expansion.
///
/// By the time a `LateLintPass` sees a `panic!(...)` or `format!(...)` call,
/// the HIR has already desugared it into an opaque
/// `core::panicking::panic_fmt(Arguments::new_v1(...))`-shaped call.
/// Pattern-matching that expanded shape to recover the original argument
/// count is exactly the false-positive trap issue #108 warns about, so
/// instead this early pass (mirroring clippy's own
/// `clippy_lints::utils::format_args_collector::FormatArgsCollector`, the
/// exact mechanism named in the issue) records the pre-expansion AST
/// [`FormatArgs`](rustc_ast::FormatArgs) node for every `format_args!`
/// expansion, keyed by span. [`FormattedPanicPayload`] later looks these up
/// through [`FormatArgsStorage::get`] to ask a much simpler, reliable
/// question: "how many arguments did the original macro invocation have?"
struct FormatArgsCollector {
    format_args: rustc_data_structures::fx::FxHashMap<rustc_span::Span, rustc_ast::FormatArgs>,
    storage: FormatArgsStorage,
}

impl FormatArgsCollector {
    fn new(storage: FormatArgsStorage) -> Self {
        Self {
            format_args: rustc_data_structures::fx::FxHashMap::default(),
            storage,
        }
    }
}

rustc_session::impl_lint_pass!(FormatArgsCollector => []);

impl EarlyLintPass for FormatArgsCollector {
    fn check_expr(&mut self, _cx: &EarlyContext<'_>, expr: &rustc_ast::Expr) {
        if let rustc_ast::ExprKind::FormatArgs(args) = &expr.kind {
            self.format_args
                .insert(expr.span.with_parent(None), (**args).clone());
        }
    }

    fn check_crate_post(&mut self, _cx: &EarlyContext<'_>, _krate: &rustc_ast::Crate) {
        self.storage.set(std::mem::take(&mut self.format_args));
    }
}

/// Late pass backing [`FORMATTED_PANIC_PAYLOAD`]. Holds the [`FormatArgsStorage`]
/// populated by [`FormatArgsCollector`] so it can distinguish a zero-argument
/// `panic!("literal")` (cheap: no `core::fmt` machinery) from a formatted
/// `panic!("{} ...", x)` (pulls in `core::fmt`, both inflating the compiled
/// WASM and running formatting instructions on the failure path).
pub struct FormattedPanicPayload {
    format_args: FormatArgsStorage,
}

impl FormattedPanicPayload {
    fn new(format_args: FormatArgsStorage) -> Self {
        Self { format_args }
    }
}

rustc_session::impl_lint_pass!(FormattedPanicPayload => [FORMATTED_PANIC_PAYLOAD]);

const FORMATTED_PANIC_PAYLOAD_HELP: &str = "formatted messages pull core::fmt into the contract (binary size on every deploy) and run \
     formatting instructions on the failure path; use panic_with_error!(env, Error::Variant) with \
     a #[contracterror] enum instead, which compiles to a plain integer error code with neither cost";

const FORMATTED_PANIC_PAYLOAD_MSG: &str =
    "formatted panic payload pulls in string-formatting machinery";

/// Strips any number of leading `&`s, returning the innermost referent.
///
/// Used to see through `.expect(&format!(...))`: the argument HIR node is the
/// hand-written `&format!(...)` (`AddrOf`), not the `format!(...)` call
/// itself, and only the latter's span actually originates from a macro
/// expansion.
fn peel_ref_expr<'tcx>(mut expr: &'tcx hir::Expr<'tcx>) -> &'tcx hir::Expr<'tcx> {
    while let hir::ExprKind::AddrOf(_, _, inner) = expr.kind {
        expr = inner;
    }
    expr
}

/// Whether `expr` — a `format!(...)` call — is, modulo any number of `&`
/// wrappers, the message argument of an enclosing `.expect(...)` call.
///
/// Both the standalone-`format!` check and the `.expect(&format!(...))`
/// check in [`FormattedPanicPayload::check_expr`] would otherwise fire on
/// the same source expression (the HIR visitor calls `check_expr` on every
/// node, including the nested `format!(...)` call), producing two warnings
/// for one problem. When this returns `true`, the standalone-`format!`
/// branch stays silent and lets the `.expect(...)` branch report a single
/// warning pinned at the more actionable outer call.
fn is_expect_format_message<'tcx>(cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) -> bool {
    let mut current = expr;
    while let Some(parent) = get_parent_expr(cx, current) {
        match parent.kind {
            hir::ExprKind::AddrOf(_, _, _) => current = parent,
            hir::ExprKind::MethodCall(path_segment, _receiver, args, _span) => {
                return path_segment.ident.name.as_str() == "expect"
                    && matches!(args, [message_arg] if message_arg.hir_id == current.hir_id);
            }
            _ => return false,
        }
    }
    false
}

impl<'tcx> LateLintPass<'tcx> for FormattedPanicPayload {
    /// Flags three call shapes, all of which pull `core::fmt` formatting
    /// machinery into the compiled contract:
    ///
    /// 1. Any `format!(...)` invocation.
    /// 2. `panic!(...)` when the original macro call had at least one
    ///    formatting argument (`panic!("plain literal")` — zero arguments —
    ///    is cheap and is not flagged).
    /// 3. `.expect(&format!(...))` — an `.expect()` call whose message
    ///    argument's expansion root is a `format!` call.
    ///
    /// Each shape is identified by checking the expression's macro
    /// *expansion site* via `clippy_utils::macros` (`root_macro_call_first_node`,
    /// `is_panic`, and the `format_macro` diagnostic item), never by pattern-matching
    /// the desugared HIR shape those macros expand to — see the module-level
    /// docs on [`FormatArgsCollector`] for why that distinction matters here.
    ///
    /// Skipped entirely under `#[cfg(test)]` (on the enclosing function or an
    /// enclosing `mod { .. }`), via `clippy_utils::is_in_test`. Distinguishing
    /// contract code from test code more precisely (e.g. by proving an
    /// expression is only reachable from a `#[contractimpl]` entrypoint)
    /// would need a call-graph reachability analysis; that was considered and
    /// rejected as too invasive/fragile for a first version — see the PR
    /// description for the full rationale.
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        if let Some(macro_call) = root_macro_call_first_node(cx, expr) {
            if cx
                .tcx
                .is_diagnostic_item(rustc_span::sym::format_macro, macro_call.def_id)
            {
                if !is_expect_format_message(cx, expr) && !is_in_test(cx.tcx, expr.hir_id) {
                    span_lint_and_help(
                        cx,
                        FORMATTED_PANIC_PAYLOAD,
                        macro_call.span,
                        FORMATTED_PANIC_PAYLOAD_MSG,
                        None,
                        FORMATTED_PANIC_PAYLOAD_HELP,
                    );
                }
                return;
            }

            if is_panic(cx, macro_call.def_id)
                && let Some(format_args) = self.format_args.get(cx, expr, macro_call.expn)
                && !format_args.arguments.all_args().is_empty()
                && !is_in_test(cx.tcx, expr.hir_id)
            {
                span_lint_and_help(
                    cx,
                    FORMATTED_PANIC_PAYLOAD,
                    macro_call.span,
                    FORMATTED_PANIC_PAYLOAD_MSG,
                    None,
                    FORMATTED_PANIC_PAYLOAD_HELP,
                );
            }
            return;
        }

        if let hir::ExprKind::MethodCall(path_segment, _receiver, args, _span) = expr.kind
            && path_segment.ident.name.as_str() == "expect"
            && let [message_arg] = args
        {
            let inner = peel_ref_expr(message_arg);
            if let Some(macro_call) = root_macro_call_first_node(cx, inner)
                && cx
                    .tcx
                    .is_diagnostic_item(rustc_span::sym::format_macro, macro_call.def_id)
                && !is_in_test(cx.tcx, expr.hir_id)
            {
                span_lint_and_help(
                    cx,
                    FORMATTED_PANIC_PAYLOAD,
                    expr.span,
                    FORMATTED_PANIC_PAYLOAD_MSG,
                    None,
                    FORMATTED_PANIC_PAYLOAD_HELP,
                );
            }
        }
    }
}

#[derive(Default)]
pub struct UnboundedRecursion {
    /// Call graph edges collected while walking every function body:
    /// `(caller_def_id, call_expr_hir_id, callee_def_id)`.
    edges: Vec<(DefId, HirId, DefId)>,
}

rustc_session::impl_lint_pass!(UnboundedRecursion => [UNBOUNDED_RECURSION]);

impl<'tcx> LateLintPass<'tcx> for UnboundedRecursion {
    fn check_fn(
        &mut self,
        cx: &LateContext<'tcx>,
        kind: FnKind<'tcx>,
        _decl: &'tcx hir::FnDecl<'tcx>,
        body: &'tcx hir::Body<'tcx>,
        _span: rustc_span::Span,
        def_id: LocalDefId,
    ) {
        // Only analyze free functions and methods. Recursion through closures,
        // trait objects and function pointers is out of scope: the call target
        // cannot be resolved to a single local `DefId`, so it is never recorded
        // as an edge and therefore never forms a cycle we would report.
        if !matches!(kind, FnKind::ItemFn(..) | FnKind::Method(..)) {
            return;
        }

        let mut collector = FnCallCollector {
            cx,
            caller: def_id.to_def_id(),
            edges: &mut self.edges,
        };
        collector.visit_body(body);
    }

    fn check_crate_post(&mut self, cx: &LateContext<'tcx>) {
        analyze_recursion(cx, &self.edges);
    }
}

/// Walks a single function body and records `(caller, call_site, callee)` edges
/// for every call whose target resolves to a local function definition.
struct FnCallCollector<'a, 'tcx> {
    cx: &'a LateContext<'tcx>,
    caller: DefId,
    edges: &'a mut Vec<(DefId, HirId, DefId)>,
}

impl<'a, 'tcx> Visitor<'tcx> for FnCallCollector<'a, 'tcx> {
    fn visit_expr(&mut self, expr: &'tcx hir::Expr<'tcx>) {
        match expr.kind {
            hir::ExprKind::Call(callee, _args) => {
                if let hir::ExprKind::Path(qpath) = callee.kind
                    && let Some(callee_id) = self.cx.qpath_res(&qpath, callee.hir_id).opt_def_id()
                    && callee_id.is_local()
                {
                    self.edges.push((self.caller, expr.hir_id, callee_id));
                }
            }
            hir::ExprKind::MethodCall(..) => {
                if let Some(callee_id) = self.cx.typeck_results().type_dependent_def_id(expr.hir_id)
                    && callee_id.is_local()
                {
                    self.edges.push((self.caller, expr.hir_id, callee_id));
                }
            }
            // Recursion through closures is out of scope; do not look inside them.
            hir::ExprKind::Closure(..) => return,
            _ => {}
        }
        intravisit::walk_expr(self, expr);
    }

    // Nested items are separate definitions; do not attribute their calls to the
    // enclosing function.
    fn visit_item(&mut self, _item: &'tcx hir::Item<'tcx>) {}
}

/// Verdict for a single recursive call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Boundedness {
    /// Recursion depth is demonstrably caller-controlled -> report.
    Unbounded,
    /// Recursion depth is provably fixed at compile time -> stay silent.
    Bounded,
    /// Could not prove either way -> stay silent.
    Unknown,
}

/// Verdict for a single argument passed at a recursive call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArgB {
    Unbounded,
    Const,
    Unknown,
}

fn analyze_recursion(cx: &LateContext<'_>, edges: &[(DefId, HirId, DefId)]) {
    // Adjacency list: caller -> callees.
    let mut adj: HashMap<DefId, Vec<DefId>> = HashMap::new();
    for (caller, _hir, callee) in edges {
        adj.entry(*caller).or_default().push(*callee);
    }

    for &(caller, call_hir, callee) in edges {
        // Only edges that close a cycle back to the caller are recursion.
        if !can_reach(&adj, callee, caller) {
            continue;
        }
        // `#[cfg(test)]` code never reaches the built contract, so its depth is
        // not a chain cost (`formatted_panic_payload` exempts it too).
        if is_in_test(cx.tcx, call_hir) {
            continue;
        }
        // `typeck_results()` is only valid inside a body, so fetch the
        // typeck results for the function that owns this call site.
        let owner = cx.tcx.hir_enclosing_body_owner(call_hir);
        let tyck = cx.tcx.typeck(owner);
        if call_boundedness(cx, tyck, cx.tcx.hir_expect_expr(call_hir)) == Boundedness::Unbounded {
            let cycle = find_cycle(&adj, caller, callee, caller);
            let names: Vec<String> = cycle
                .iter()
                .map(|d| cx.tcx.item_name(*d).to_string())
                .collect();
            let cycle_str = names.join(" -> ");
            span_lint_and_help(
                cx,
                UNBOUNDED_RECURSION,
                cx.tcx.hir_expect_expr(call_hir).span,
                "unbounded recursion in contract function",
                None,
                format!(
                    "recursion depth is driven by caller input (e.g. over a caller-supplied Vec/&[T] length). Bound the depth or rewrite as an iterative loop. Cycle: {cycle_str}"
                ),
            );
        }
    }
}

/// Returns `true` if there is a non-trivial path from `from` to `to` in `adj`.
fn can_reach(adj: &HashMap<DefId, Vec<DefId>>, from: DefId, to: DefId) -> bool {
    let mut stack: Vec<DefId> = adj.get(&from).cloned().unwrap_or_default();
    let mut seen: HashSet<DefId> = HashSet::new();
    while let Some(cur) = stack.pop() {
        if cur == to {
            return true;
        }
        if seen.insert(cur)
            && let Some(next) = adj.get(&cur)
        {
            stack.extend(next.iter().copied());
        }
    }
    false
}

/// Builds one representative cycle path `start -> ... -> target`, entering
/// through `first` (a direct successor of `start` that reaches `target`).
fn find_cycle(
    adj: &HashMap<DefId, Vec<DefId>>,
    start: DefId,
    first: DefId,
    target: DefId,
) -> Vec<DefId> {
    let mut path = vec![start];

    fn go(
        cur: DefId,
        adj: &HashMap<DefId, Vec<DefId>>,
        target: DefId,
        path: &mut Vec<DefId>,
    ) -> bool {
        path.push(cur);
        if cur == target {
            return true;
        }
        if let Some(next) = adj.get(&cur) {
            for n in next {
                if *n == target {
                    path.push(*n);
                    return true;
                }
                if !path.contains(n) && go(*n, adj, target, path) {
                    return true;
                }
            }
        }
        path.pop();
        false
    }

    if go(first, adj, target, &mut path) {
        path
    } else {
        vec![start, target]
    }
}

fn call_boundedness<'tcx>(
    cx: &LateContext<'tcx>,
    tyck: &ty::TypeckResults<'tcx>,
    call: &'tcx hir::Expr<'tcx>,
) -> Boundedness {
    let mut args: Vec<&'tcx hir::Expr<'tcx>> = Vec::new();
    match call.kind {
        hir::ExprKind::Call(_, a) => args.extend(a.iter()),
        hir::ExprKind::MethodCall(_, recv, a, _) => {
            args.push(recv);
            args.extend(a.iter());
        }
        _ => return Boundedness::Unknown,
    }

    let mut any_unbounded = false;
    let mut all_const = !args.is_empty();

    for arg in &args {
        match arg_boundedness(cx, tyck, arg) {
            ArgB::Unbounded => any_unbounded = true,
            ArgB::Const => {}
            ArgB::Unknown => all_const = false,
        }
    }

    if any_unbounded {
        Boundedness::Unbounded
    } else if all_const {
        Boundedness::Bounded
    } else {
        Boundedness::Unknown
    }
}

fn arg_boundedness<'tcx>(
    cx: &LateContext<'tcx>,
    tyck: &ty::TypeckResults<'tcx>,
    arg: &'tcx hir::Expr<'tcx>,
) -> ArgB {
    // A caller-supplied collection (Vec/String/&[T]/...) threaded into the
    // recursive call with no structural progress is caller-controlled depth.
    if let hir::ExprKind::Path(hir::QPath::Resolved(None, path)) = arg.kind
        && matches!(path.res, hir::def::Res::Local(_))
    {
        let ty = tyck.expr_ty(arg).peel_refs();
        match ty.kind() {
            ty::TyKind::Slice(_) => return ArgB::Unbounded,
            ty::TyKind::Adt(adt, _) => {
                let name = cx.tcx.item_name(adt.did()).to_string();
                if matches!(name.as_str(), "Vec" | "String" | "VecDeque" | "LinkedList") {
                    return ArgB::Unbounded;
                }
            }
            _ => {}
        }
    }

    // Slicing / tail consumption of caller data: `x[..]`, `x[1..]`, `&x[1..]`,
    // `x.to_vec()` on a slice, `x.pop()`, `x.split_first()`, ...
    if is_slicing(arg) {
        return ArgB::Unbounded;
    }

    if is_const_expr(arg) {
        return ArgB::Const;
    }

    ArgB::Unknown
}

fn is_slicing<'tcx>(expr: &'tcx hir::Expr<'tcx>) -> bool {
    match expr.kind {
        hir::ExprKind::Index(_, idx, _) => is_range(idx),
        hir::ExprKind::AddrOf(_, _, inner) => is_slicing(inner),
        hir::ExprKind::MethodCall(seg, _recv, _args, _) => matches!(
            seg.ident.name.as_str(),
            "to_vec"
                | "to_string"
                | "pop"
                | "split_first"
                | "split_last"
                | "split_off"
                | "drain"
                | "remove"
        ),
        _ => false,
    }
}

fn is_range<'tcx>(expr: &'tcx hir::Expr<'tcx>) -> bool {
    // Range literals desugar to `Range*` struct constructors, so detect them by
    // their desugaring span rather than a dedicated `ExprKind` variant.
    expr.span.is_desugaring(DesugaringKind::RangeExpr)
}

pub(crate) fn is_const_expr<'tcx>(expr: &'tcx hir::Expr<'tcx>) -> bool {
    match expr.kind {
        hir::ExprKind::Lit(_) => true,
        hir::ExprKind::Array(elems) => elems.iter().all(|e| is_const_expr(e)),
        hir::ExprKind::Unary(_, e) => is_const_expr(e),
        hir::ExprKind::Binary(_, a, b) => is_const_expr(a) && is_const_expr(b),
        hir::ExprKind::AddrOf(_, _, e) => is_const_expr(e),
        hir::ExprKind::Tup(elems) => elems.iter().all(|e| is_const_expr(e)),
        hir::ExprKind::Path(hir::QPath::Resolved(None, path)) => matches!(
            path.res,
            hir::def::Res::Def(rustc_hir::def::DefKind::Const { .. }, _)
                | hir::def::Res::Def(rustc_hir::def::DefKind::AssocConst { .. }, _)
                | hir::def::Res::Def(rustc_hir::def::DefKind::Static { .. }, _)
        ),
        _ => false,
    }
}

// on Unix versus `ui\x.rs` on Windows -- so a single set of fixtures cannot
// satisfy both. This never surfaced before because the Windows job failed at
// checkout and never reached the test step.
#[cfg(not(target_os = "windows"))]
#[test]
fn ui() {
    dylint_testing::ui_test(env!("CARGO_PKG_NAME"), "ui");
}

#[test]
fn ui_fixtures_match_registered_lints_and_have_no_unknown_lint_warnings() {
    let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let lib_rs = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"),
    )
    .expect("lib.rs must be readable");

    // Extract registered lint names
    let start_marker = "lint_store.register_lints(&[";
    let start = lib_rs
        .find(start_marker)
        .expect("register_lints must exist in lib.rs");
    let content_after = &lib_rs[start + start_marker.len()..];
    let end = content_after
        .find("]);")
        .expect("end of register_lints must exist");
    let registered_names: std::collections::HashSet<String> = content_after[..end]
        .lines()
        .map(|l| l.trim().trim_end_matches(',').to_lowercase())
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .collect();

    for entry in std::fs::read_dir(&ui_dir)
        .expect("ui dir must exist")
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("valid file stem");
            if stem != "main" {
                assert!(
                    registered_names.contains(&stem.to_lowercase()),
                    "UI fixture '{:?}' does not match any registered lint in register_lints",
                    path
                );
            }

            // A fixture with no blessed golden asserts nothing: the harness
            // compares against the `.stderr` sibling, so its Should-Warn /
            // Should-not-warn annotations are unenforced without one.
            let golden = path.with_extension("stderr");
            assert!(
                golden.exists(),
                "UI fixture '{:?}' has no blessed .stderr golden at {:?}",
                path,
                golden
            );
        }

        if path.extension().and_then(|ext| ext.to_str()) == Some("stderr") {
            let content = std::fs::read_to_string(&path).expect("stderr must be readable");
            assert!(
                !content.contains("unknown lint:"),
                "UI stderr '{:?}' contains unknown lint warning:\n{}",
                path,
                content
            );
        }
    }

    // Every registered lint must have a dedicated UI fixture so a lint can
    // never ship (or regress) without a test that exercises it directly.
    for name in registered_names {
        let fixture = ui_dir.join(format!("{name}.rs"));
        assert!(
            fixture.exists(),
            "registered lint '{name}' has no dedicated UI fixture at {:?}",
            fixture
        );
    }
}

/// Benchmarks the read/write matching lookup backing
/// [`STORAGE_WRITE_WITHOUT_READ`] — a `HashSet::contains` lookup (current)
/// against the `Vec::iter().any()` scan it replaced — on synthetic data
/// sized to approximate a function body with many storage operations.
/// Not a correctness test beyond the parity assertion: mirrors
/// `cargo-cost-lint/benches/linter_performance.rs`'s `Instant`-based,
/// no-hard-assertion-on-timing reporting style, since this workspace has
/// no Criterion dependency.
#[test]
fn storage_write_without_read_lookup_benchmark() {
    const N: usize = 500;

    let reads: HashSet<(String, String)> = (0..N)
        .map(|i| (format!("storage_{}", i % 7), format!("key_{i}")))
        .collect();
    let writes: Vec<(String, String)> = (0..N)
        .map(|i| (format!("storage_{}", i % 7), format!("other_key_{i}")))
        .collect();
    let reads_vec: Vec<(String, String)> = reads.iter().cloned().collect();

    let started = std::time::Instant::now();
    let hashset_misses = writes
        .iter()
        .filter(|(receiver, key)| !reads.contains(&(receiver.clone(), key.clone())))
        .count();
    let hashset_elapsed = started.elapsed();

    let started = std::time::Instant::now();
    let vec_misses = writes
        .iter()
        .filter(|(w_receiver, w_key)| {
            !reads_vec
                .iter()
                .any(|(r_receiver, r_key)| r_receiver == w_receiver && r_key == w_key)
        })
        .count();
    let vec_elapsed = started.elapsed();

    assert_eq!(
        hashset_misses, vec_misses,
        "HashSet and Vec lookups must agree on which writes are missing a read"
    );

    eprintln!(
        "storage_write_without_read_lookup/{N}x{N}: hashset={hashset_elapsed:?} vec_scan={vec_elapsed:?}"
    );
}

/**
 * Guard: every registered lint must have at least one emitting site (#785).
 *
 * A lint that is declared, registered and documented but never named in a
 * `span_lint*` call gives an operator who denies it a clean run and a false
 * belief that the pattern is checked. This test walks every `.rs` file under
 * `soroban_cost_lints/src/`, collects the lint constants that appear as the
 * first argument of a `span_lint*` diagnostic call, and fails when any
 * `LINT_METADATA` entry has no such site — so the phantom-lint drift this
 * guard was written for cannot come back silently.
 */
#[test]
fn registered_lints_all_have_emitting_sites() {
    let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    let mut emitting: HashSet<String> = HashSet::new();
    let mut stack: Vec<std::path::PathBuf> = vec![src_dir.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)
            .expect("src dir must exist")
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let content = std::fs::read_to_string(&path).expect("source must be readable");
            let mut from = 0;
            while let Some(rel) = content[from..].find("span_lint") {
                let window = &content[from + rel..];
                // The lint constant is the first ALL_CAPS identifier after
                // `span_lint*(` — allow an intervening `cx,`/newline which the
                // call style of this crate uses freely.
                let mut upper: Option<String> = None;
                for (i, ch) in window.char_indices() {
                    if ch == ';' {
                        break;
                    }
                    if ch.is_ascii_uppercase() {
                        let rest = &window[i..];
                        let len = rest
                            .find(|c: char| !(c.is_ascii_uppercase() || c == '_'))
                            .unwrap_or(rest.len());
                        let candidate = &rest[..len];
                        if candidate.len() > 4 && !candidate.ends_with('_') {
                            upper = Some(candidate.to_string());
                        }
                        break;
                    }
                }
                if let Some(name) = upper {
                    emitting.insert(name);
                }
                from += rel + "span_lint".len();
            }
        }
    }

    for meta in LINT_METADATA {
        let constant = meta.name.to_uppercase();
        assert!(
            emitting.contains(&constant),
            "registered lint `{}` (constant `{}`) has no emitting span_lint* site in src/ — \
             implement its pass or remove the lint from registration and docs",
            meta.name,
            constant
        );
    }
}

/// Boundary pin for `LintCategory::as_str` (issues #1167, #1201).
///
/// `as_str` takes no argument, so its entire input space is the set of variants.
/// Its output is the section label that the generated reference prints, so an
/// empty or duplicated label does not break one diagnostic — it mis-files a
/// whole category of them. Each variant is pinned to its exact label, and the
/// set is pinned to stay non-empty and unique.
#[test]
fn lint_category_labels_are_pinned() {
    let categories = [
        (LintCategory::Storage, "Storage"),
        (LintCategory::Compute, "Compute"),
        (LintCategory::Memory, "Memory"),
        (LintCategory::Host, "Host"),
        (LintCategory::Security, "Security"),
    ];

    let mut labels = std::collections::HashSet::new();
    for (category, expected) in categories {
        let label = category.as_str();
        assert_eq!(label, expected, "{expected} variant drifted");
        assert!(!label.is_empty(), "{expected} must never render empty");
        assert!(
            labels.insert(label),
            "two variants render the label `{label}`, so generated docs would merge them"
        );
    }
    assert_eq!(labels.len(), categories.len());
}

/// Non-boundary case for `LintCategory::as_str` (issues #1167, #1201): the
/// labels are consumed by the docs generator, which buckets a lint by the
/// `category:` text of its `LINT_METADATA` row
/// (`LintCategory::Storage` stripped to `Storage`) and files anything it does not
/// recognise under `Other`. That parse never calls `as_str`, so the two can
/// drift without any other test noticing — this pins the rendered labels against
/// the generator's own `CATEGORY_ORDER`.
#[test]
fn as_str_labels_match_the_docs_generator_category_order() {
    let mut generator = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    generator.push("..");
    generator.push("tools");
    generator.push("generate-lint-docs");
    generator.push("src");
    generator.push("main.rs");
    let source = std::fs::read_to_string(&generator)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", generator.display()));
    let marker = "const CATEGORY_ORDER: [&str;";
    let start = source
        .find(marker)
        .expect("the docs generator must declare CATEGORY_ORDER");
    // The declaration is `const CATEGORY_ORDER: [&str; 5] = [...]`, so the value
    // list is the bracketed group after the `=`, not the one in the type.
    let list = source[start..]
        .split_once("= [")
        .and_then(|(_, rhs)| rhs.split_once(']'))
        .map(|(inner, _)| inner)
        .expect("CATEGORY_ORDER must be assigned a bracketed array literal");
    let known: Vec<&str> = list
        .split(',')
        .map(|entry| entry.trim().trim_matches('"'))
        .filter(|entry| !entry.is_empty())
        .collect();

    let categories = [
        LintCategory::Storage,
        LintCategory::Compute,
        LintCategory::Memory,
        LintCategory::Host,
        LintCategory::Security,
    ];
    for category in categories {
        let label = category.as_str();
        assert!(
            known.contains(&label),
            "`{label}` is not in the generator's CATEGORY_ORDER {known:?}, so its lints \
             would land in the `Other` section"
        );
    }

    for meta in LINT_METADATA {
        let label = meta.category.as_str();
        assert!(
            known.contains(&label),
            "lint `{}` renders category `{label}`, which the docs generator does not know",
            meta.name
        );
    }
}
