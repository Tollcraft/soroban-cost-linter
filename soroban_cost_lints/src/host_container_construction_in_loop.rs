//! `host_container_construction_in_loop` — flags `new` on a Soroban SDK host
//! container (`Vec`, `Map`, or `Bytes`) inside a loop.
//!
//! Every construction creates a fresh host object and a host object-table
//! handle. Doing it per iteration churns the object table even when the
//! container starts empty and could be reused or hoisted.
//!
//! The call is resolved through `type_dependent_def_id`: only an associated
//! function named `new` whose result has one of the three SDK container types
//! is reported. A same-named local type, `std` collections, and other
//! constructors such as `with_capacity` stay silent. The loop gate reuses
//! [`enclosing_loop`], matching the sibling loop-gated passes.

use clippy_utils::diagnostics::span_lint_and_help;
use rustc_hir as hir;
use rustc_lint::{LateContext, LateLintPass};
use rustc_session::declare_lint_pass;

use crate::{
    HOST_CONTAINER_CONSTRUCTION_IN_LOOP, SOROBAN_CONTAINER_TYPES, enclosing_loop, is_type_match,
};

declare_lint_pass!(HostContainerConstructionInLoop => [HOST_CONTAINER_CONSTRUCTION_IN_LOOP]);

const MSG: &str = "host container constructed inside a loop";
const HELP: &str = "hoist the container out of the loop or clear and reuse it instead of allocating a new one per iteration";

impl<'tcx> LateLintPass<'tcx> for HostContainerConstructionInLoop {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx hir::Expr<'tcx>) {
        let hir::ExprKind::Call(callee, _args) = expr.kind else {
            return;
        };
        // `Vec::new()` is a type-relative associated function call. A plain
        // function called `new` is not this pattern even if it returns a host
        // container.
        let hir::ExprKind::Path(hir::QPath::TypeRelative(..)) = callee.kind else {
            return;
        };
        let Some(def_id) = cx
            .typeck_results()
            .type_dependent_def_id(expr.hir_id)
            .or_else(|| match callee.kind {
                hir::ExprKind::Path(qpath) => cx.qpath_res(&qpath, callee.hir_id).opt_def_id(),
                _ => None,
            })
        else {
            return;
        };
        if cx.tcx.item_name(def_id).as_str() != "new"
            || !is_type_match(
                cx,
                cx.typeck_results().expr_ty(expr),
                SOROBAN_CONTAINER_TYPES,
            )
            || enclosing_loop(cx, expr).is_none()
        {
            return;
        }

        span_lint_and_help(
            cx,
            HOST_CONTAINER_CONSTRUCTION_IN_LOOP,
            expr.span,
            MSG,
            None,
            HELP,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{HELP, MSG};

    #[test]
    fn diagnostics_name_the_host_container() {
        assert!(MSG.contains("host container"));
        assert!(HELP.contains("loop"));
    }
}
