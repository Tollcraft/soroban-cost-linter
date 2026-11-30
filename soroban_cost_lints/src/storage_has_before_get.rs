//! `storage_has_before_get` — flags a storage `has` probe used as an `if`
//! condition or a `match` guard when the guarded block then `get`s the same
//! accessor and key.
//!
//! `get` already returns `Option`, so the presence probe is a second metered
//! ledger read on the hit path. `soroban_redundant_storage_read` owns the
//! statement-pair form (`has(&k); get(&k);`) because it tracks one block's
//! top-level statements; this pass covers only the control-flow shape that
//! tracker cannot see: the probe in the condition, the read in the body.
//!
//! A `set` of the same key before the guarded `get` suppresses the report
//! because the write changes what the read would observe. Deeper control flow
//! inside the guarded block is deliberately out of scope.

use clippy_utils::diagnostics::span_lint_and_help;
use clippy_utils::source::snippet_opt;
use rustc_hir as hir;
use rustc_lint::{LateContext, LateLintPass};
use rustc_middle::ty;
use rustc_session::declare_lint_pass;
use rustc_span::def_id::DefId;

use crate::{SOROBAN_STORAGE_TYPES, STORAGE_HAS_BEFORE_GET, is_type_match};

declare_lint_pass!(StorageHasBeforeGet => [STORAGE_HAS_BEFORE_GET]);

const MSG: &str = "storage has() probe before get() of the same key";
const HELP: &str = "get() already returns Option: use its result to test presence instead of reading the key twice";

/// One recognised storage operation on `(accessor definition, key text)`.
struct StorageOp {
    accessor: DefId,
    key: String,
}

impl<'tcx> LateLintPass<'tcx> for StorageHasBeforeGet {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        match expr.kind {
            hir::ExprKind::If(condition, then_block, _else_block) => {
                check_guarded(cx, condition, then_block);
            }
            hir::ExprKind::Match(_scrutinee, arms, _source) => {
                for arm in arms {
                    if let Some(guard) = arm.guard {
                        check_guarded(cx, guard, arm.body);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Reports a `has` in `condition` when the guarded body reads the same key
/// with `get` before any `set` of that key changes it.
fn check_guarded<'tcx>(
    cx: &LateContext<'tcx>,
    condition: &'tcx hir::Expr<'tcx>,
    body: &'tcx hir::Expr<'tcx>,
) {
    let Some(probe) = extract_storage_op(cx, condition, "has") else {
        return;
    };

    for expr in top_level_exprs(body) {
        if let Some(read) = extract_storage_op(cx, expr, "get")
            && read.accessor == probe.accessor
            && read.key == probe.key
        {
            span_lint_and_help(cx, STORAGE_HAS_BEFORE_GET, condition.span, MSG, None, HELP);
            return;
        }
        if let Some(write) = extract_storage_op(cx, expr, "set")
            && write.accessor == probe.accessor
            && write.key == probe.key
        {
            return;
        }
    }
}

/// Top-level expressions of a guarded body, in source order.
fn top_level_exprs<'tcx>(body: &'tcx hir::Expr<'tcx>) -> Vec<&'tcx hir::Expr<'tcx>> {
    let hir::ExprKind::Block(block, _) = body.kind else {
        return vec![body];
    };

    let mut exprs: Vec<&'tcx hir::Expr<'tcx>> = block
        .stmts
        .iter()
        .filter_map(|stmt| match stmt.kind {
            hir::StmtKind::Let(&hir::LetStmt {
                init: Some(init), ..
            }) => Some(init),
            hir::StmtKind::Expr(expr) | hir::StmtKind::Semi(expr) => Some(expr),
            _ => None,
        })
        .collect();
    exprs.extend(block.expr);
    exprs
}

/// Classifies `expr` as an operation of `method` on a recognised storage
/// accessor, extracting the accessor definition and the borrow-stripped key.
fn extract_storage_op<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx hir::Expr<'tcx>,
    method: &str,
) -> Option<StorageOp> {
    let hir::ExprKind::MethodCall(segment, receiver, args, _) = expr.kind else {
        return None;
    };
    if segment.ident.as_str() != method {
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
    let key = snippet_opt(cx, key_inner.span)?.trim().to_owned();

    Some(StorageOp {
        accessor: adt.did(),
        key,
    })
}

#[cfg(test)]
mod tests {
    use super::{HELP, MSG};

    #[test]
    fn diagnostics_name_both_storage_calls() {
        assert!(MSG.contains("has()") && MSG.contains("get()"));
        assert!(HELP.contains("Option"));
    }
}
