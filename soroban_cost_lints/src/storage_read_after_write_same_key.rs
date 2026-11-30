//! `storage_read_after_write_same_key` — flags the first `get` of a storage key
//! after that same accessor and key were written with `set` in one function.
//!
//! `set(&k, &v)` hands the caller the value that a following `get(&k)` reads
//! back. The read re-encodes and decodes a value the body already owns and pays
//! another metered ledger read. Reuse the written value instead.
//!
//! Detection is one ordered walk of each body, not a per-block scan: a `get`
//! nested in an `if` after the `set` is still seen. State is tracked per
//! `(accessor, key text)` pair. A second `set` of the same pair before the read
//! suppresses the finding because consecutive writes already have their own
//! lint, and only the first read after a write is reported — repeated reads
//! belong to `soroban_redundant_storage_read`.

use std::collections::HashMap;

use clippy_utils::diagnostics::span_lint_and_help;
use clippy_utils::source::snippet_opt;
use rustc_hir as hir;
use rustc_hir::intravisit::{self, Visitor};
use rustc_lint::{LateContext, LateLintPass};
use rustc_middle::ty;
use rustc_session::declare_lint_pass;
use rustc_span::Span;
use rustc_span::def_id::DefId;

use crate::{SOROBAN_STORAGE_TYPES, STORAGE_READ_AFTER_WRITE_SAME_KEY, is_type_match};

declare_lint_pass!(StorageReadAfterWriteSameKey => [STORAGE_READ_AFTER_WRITE_SAME_KEY]);

const MSG: &str = "storage read after writing the same key re-reads a value already available";
const HELP: &str = "reuse the value passed to set() instead of reading the key again";

/// Identity of a storage key: the accessor type plus the borrow-stripped source
/// text of the key expression.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct StorageKey {
    accessor: DefId,
    text: String,
}

/// What happened to one key since the last read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum WriteState {
    #[default]
    Clear,
    /// Exactly one write since the last read: the next read is redundant.
    Pending,
    /// Two or more writes since the last read: already covered by another lint.
    Suppressed,
}

enum StorageOp {
    Set(StorageKey),
    Get { key: StorageKey, span: Span },
}

/// Advances a key's state after another `set`: one write is actionable, two or
/// more are already covered by the consecutive-write lints.
fn next_write_state(state: WriteState) -> WriteState {
    match state {
        WriteState::Clear => WriteState::Pending,
        WriteState::Pending | WriteState::Suppressed => WriteState::Suppressed,
    }
}

impl<'tcx> LateLintPass<'tcx> for StorageReadAfterWriteSameKey {
    fn check_body(&mut self, cx: &LateContext<'tcx>, body: &hir::Body<'tcx>) {
        let mut visitor = OrderedBodyVisitor {
            cx,
            writes: HashMap::new(),
        };
        visitor.visit_expr(body.value);
    }
}

/// Walks the whole body in evaluation order, keeping one state map across
/// nested blocks instead of restarting it at each block boundary.
struct OrderedBodyVisitor<'a, 'tcx> {
    cx: &'a LateContext<'tcx>,
    writes: HashMap<StorageKey, WriteState>,
}

impl<'tcx> Visitor<'tcx> for OrderedBodyVisitor<'_, 'tcx> {
    fn visit_expr(&mut self, expr: &'tcx hir::Expr<'tcx>) {
        // A closure is a separate body and is visited by its own `check_body`
        // callback. Skipping it here avoids double-reporting the same read.
        if matches!(expr.kind, hir::ExprKind::Closure(_)) {
            return;
        }

        // Classify after walking the children: method receivers and arguments
        // are evaluated before the call itself.
        intravisit::walk_expr(self, expr);

        match extract_storage_op(self.cx, expr) {
            Some(StorageOp::Set(key)) => {
                let state = self.writes.entry(key).or_default();
                *state = next_write_state(*state);
            }
            Some(StorageOp::Get { key, span }) => {
                if self.writes.get(&key) == Some(&WriteState::Pending) {
                    span_lint_and_help(
                        self.cx,
                        STORAGE_READ_AFTER_WRITE_SAME_KEY,
                        span,
                        MSG,
                        None,
                        HELP,
                    );
                }
                self.writes.insert(key, WriteState::Clear);
            }
            None => {}
        }
    }
}

/// Recognises `set` and `get` calls on a recognised storage accessor.
fn extract_storage_op<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx hir::Expr<'tcx>,
) -> Option<StorageOp> {
    let hir::ExprKind::MethodCall(segment, receiver, args, _) = expr.kind else {
        return None;
    };

    let method = segment.ident.as_str();
    if method != "set" && method != "get" {
        return None;
    }

    let receiver_ty = cx.typeck_results().expr_ty(receiver);
    let ty::Adt(adt, _) = receiver_ty.peel_refs().kind() else {
        return None;
    };
    if !is_type_match(cx, receiver_ty, SOROBAN_STORAGE_TYPES) {
        return None;
    }

    let key_arg = args.first()?;
    let key_inner = if let hir::ExprKind::AddrOf(_, _, inner) = key_arg.kind {
        inner
    } else {
        key_arg
    };
    let key = StorageKey {
        accessor: adt.did(),
        text: snippet_opt(cx, key_inner.span)?.trim().to_owned(),
    };

    if method == "set" {
        Some(StorageOp::Set(key))
    } else {
        Some(StorageOp::Get {
            key,
            span: expr.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{HELP, MSG, WriteState, next_write_state};

    #[test]
    fn a_second_write_suppresses_the_pending_read() {
        assert_eq!(next_write_state(WriteState::Clear), WriteState::Pending);
        assert_eq!(
            next_write_state(WriteState::Pending),
            WriteState::Suppressed
        );
        assert_eq!(
            next_write_state(WriteState::Suppressed),
            WriteState::Suppressed
        );
    }

    #[test]
    fn diagnostics_name_the_redundant_read() {
        assert!(MSG.contains("storage read"));
        assert!(HELP.contains("set()"));
    }
}
