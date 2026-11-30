//! `map_contains_key_before_get` — flags a `Map::contains_key` probe that is
//! immediately followed by a `get` of the same key on the same map.
//!
//! `get` returns `Option<V>`, so it already answers the presence question. A
//! preceding `contains_key` pays a second metered host map lookup on the hit
//! path for information the following `get` returns anyway.
//!
//! Detection is deliberately local: the pass compares adjacent top-level
//! statements of one block, matching the receiver and the key source text. It
//! looks for `contains_key` on a `soroban_sdk::Map` resolved through its
//! definition path, so a same-named local type stays silent.

use clippy_utils::diagnostics::span_lint_and_help;
use clippy_utils::source::snippet_opt;
use rustc_hir as hir;
use rustc_lint::{LateContext, LateLintPass};
use rustc_session::declare_lint_pass;

use crate::{MAP_CONTAINS_KEY_BEFORE_GET, match_soroban_def_path, ty_adt_def};

declare_lint_pass!(MapContainsKeyBeforeGet => [MAP_CONTAINS_KEY_BEFORE_GET]);

const MSG: &str = "contains_key probe followed by get on the same map key";
const HELP: &str =
    "use the Option returned by get() to test presence instead of probing the key first";

/// A map lookup classified by method: `contains_key` starts a probe and `get`
/// can complete it.
struct MapLookup {
    method: &'static str,
    receiver: String,
    key: String,
    span: rustc_span::Span,
}

impl<'tcx> LateLintPass<'tcx> for MapContainsKeyBeforeGet {
    fn check_block(&mut self, cx: &LateContext<'tcx>, block: &'tcx hir::Block<'tcx>) {
        let exprs = block
            .stmts
            .iter()
            .filter_map(|stmt| match stmt.kind {
                hir::StmtKind::Let(&hir::LetStmt {
                    init: Some(init), ..
                }) => Some(init),
                hir::StmtKind::Expr(expr) | hir::StmtKind::Semi(expr) => Some(expr),
                _ => None,
            })
            .chain(block.expr);

        let mut previous: Option<MapLookup> = None;
        for expr in exprs {
            let current = extract_lookup(cx, expr);
            if let (Some(probe), Some(read)) = (&previous, &current)
                && probe.method == "contains_key"
                && read.method == "get"
                && probe.receiver == read.receiver
                && probe.key == read.key
            {
                span_lint_and_help(cx, MAP_CONTAINS_KEY_BEFORE_GET, probe.span, MSG, None, HELP);
            }
            previous = current;
        }
    }
}

/// Recognises a `contains_key`/`get` call on a resolved `soroban_sdk::Map`.
fn extract_lookup<'tcx>(cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) -> Option<MapLookup> {
    let hir::ExprKind::MethodCall(segment, receiver, args, _) = expr.kind else {
        return None;
    };
    let method = match segment.ident.as_str() {
        "contains_key" => "contains_key",
        "get" => "get",
        _ => return None,
    };
    if !is_soroban_map(cx, cx.typeck_results().expr_ty(receiver)) {
        return None;
    }

    let key_arg = args.first()?;
    let key = key_snippet(cx, key_arg)?;

    Some(MapLookup {
        method,
        receiver: receiver_identity(cx, receiver)?,
        key,
        span: expr.span,
    })
}

/// Whether `ty` is a `Map` from the SDK rather than a same-named local type.
fn is_soroban_map(cx: &LateContext<'_>, ty: rustc_middle::ty::Ty<'_>) -> bool {
    let Some(adt) = ty_adt_def(ty.peel_refs()) else {
        return false;
    };
    let def_id = adt.did();
    match_soroban_def_path(cx, def_id, &["soroban_sdk", "map", "Map"])
        || match_soroban_def_path(cx, def_id, &["soroban_sdk", "Map"])
}

/// Key source text with any leading borrow removed.
fn key_snippet(cx: &LateContext<'_>, expr: &hir::Expr<'_>) -> Option<String> {
    let inner = peel_refs(expr);
    snippet_opt(cx, inner.span).map(|text| text.trim().to_owned())
}

/// Identity of the map receiver: a local binding's `HirId` when available and
/// the receiver's source text otherwise. Both forms strip leading borrows and
/// dereferences so `map` and `&map` name the same map.
fn receiver_identity(cx: &LateContext<'_>, expr: &hir::Expr<'_>) -> Option<String> {
    let inner = peel_refs(expr);
    if let hir::ExprKind::Path(hir::QPath::Resolved(None, path)) = inner.kind
        && let hir::def::Res::Local(id) = path.res
    {
        return Some(format!("local:{}", id.local_id.as_u32()));
    }
    snippet_opt(cx, inner.span).map(|text| format!("text:{}", text.trim()))
}

/// Peels borrow and dereference layers from an expression.
fn peel_refs<'tcx>(mut expr: &'tcx hir::Expr<'tcx>) -> &'tcx hir::Expr<'tcx> {
    loop {
        match expr.kind {
            hir::ExprKind::AddrOf(_, _, inner) | hir::ExprKind::Unary(hir::UnOp::Deref, inner) => {
                expr = inner;
            }
            _ => return expr,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HELP, MSG};

    #[test]
    fn diagnostics_name_the_redundant_probe() {
        assert!(MSG.contains("contains_key"));
        assert!(HELP.contains("get()"));
    }
}
