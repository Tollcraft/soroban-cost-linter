//! `vec_index_in_loop` — flags walking a Soroban `Vec` by its own loop index.
//!
//! `soroban_sdk::Vec` stores its elements host-side, so every `get` and
//! `get_unchecked` is a metered host call that copies one element back into the
//! guest. `for i in 0..v.len() { v.get(i) }` therefore crosses the boundary once
//! per element to walk a collection the loop could visit in a single bulk copy.
//!
//! Detection:
//!
//! 1. the expression is a `for` loop,
//! 2. its body contains a `get` or `get_unchecked` call whose receiver resolves
//!    to `soroban_sdk::Vec` (native `std::vec::Vec` is out of scope),
//! 3. the index argument resolves to the loop's own binding, optionally through
//!    casts (`v.get(i as u32)`), and
//! 4. the receiver is not mutated inside the loop: a loop that grows or shrinks
//!    the collection is reading elements from a Vec whose contents genuinely
//!    change under it.
//!
//! Only the first qualifying read of a loop is reported, and the diagnostic
//! points at the whole `for` expression because the cost is the loop shape
//! rather than one call. A `while` or `loop` counter is a plain local rather
//! than a loop binding, so those forms stay unreported here;
//! `collection_len_in_loop_condition` owns the repeated-`len()` half of that
//! shape. A receiver that is not a plain local binding cannot be tracked for
//! mutation and is treated as unmutated.

use clippy_utils::diagnostics::span_lint_and_help;
use clippy_utils::higher::ForLoop;
use clippy_utils::res::MaybeResPath;
use rustc_hir as hir;
use rustc_hir::intravisit::{Visitor, walk_expr};
use rustc_hir::{Expr, ExprKind, HirId};
use rustc_lint::{LateContext, LateLintPass};
use rustc_session::declare_lint_pass;

use crate::{VEC_INDEX_IN_LOOP, is_type_match};

declare_lint_pass!(VecIndexInLoop => [VEC_INDEX_IN_LOOP]);

/// The exact definition path of the SDK vector, so a user type named `Vec`
/// cannot match it.
const SOROBAN_VEC_TYPES: &[&[&str]] = &[&["soroban_sdk", "vec", "Vec"]];

/// Indexed reads that pay a host call per element.
const INDEXED_METHODS: &[&str] = &["get", "get_unchecked"];

/// Methods that change a Soroban `Vec`'s contents or length, plus the
/// assignment form, which a loop can use to swap the whole collection.
const MUTATION_METHODS: &[&str] = &[
    "append",
    "clear",
    "extend_from_array",
    "insert",
    "pop_back",
    "pop_front",
    "push_back",
    "push_front",
    "remove",
    "resize",
    "set",
    "swap_remove",
    "truncate",
    "update",
];

const MSG: &str = "indexing a Soroban Vec in a loop";

const HELP: &str = "consider iterating over the collection directly using `.iter()`";

impl<'tcx> LateLintPass<'tcx> for VecIndexInLoop {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        let Some(ForLoop {
            pat, body, span, ..
        }) = ForLoop::hir(expr)
        else {
            return;
        };

        let mut loop_bindings = Vec::new();
        pat.walk_short(|binding| {
            if let hir::PatKind::Binding(_, hir_id, _, _) = binding.kind {
                loop_bindings.push(hir_id);
            }
            true
        });
        if loop_bindings.is_empty() {
            return;
        }

        let mut finder = IndexedReadFinder {
            cx,
            loop_bindings: &loop_bindings,
            body,
            found: false,
        };
        finder.visit_expr(body);
        if finder.found {
            span_lint_and_help(cx, VEC_INDEX_IN_LOOP, span, MSG, None, HELP);
        }
    }
}

/// Finds the first indexed read of a Soroban `Vec` by one of the loop bindings.
struct IndexedReadFinder<'a, 'tcx> {
    cx: &'a LateContext<'tcx>,
    loop_bindings: &'a [HirId],
    body: &'tcx Expr<'tcx>,
    found: bool,
}

impl<'tcx> Visitor<'tcx> for IndexedReadFinder<'_, 'tcx> {
    fn visit_expr(&mut self, expr: &'tcx Expr<'tcx>) {
        if self.found {
            return;
        }

        if let ExprKind::MethodCall(path_segment, receiver, [index], _) = expr.kind
            && INDEXED_METHODS.contains(&path_segment.ident.name.as_str())
            && is_type_match(
                self.cx,
                self.cx.typeck_results().expr_ty(receiver),
                SOROBAN_VEC_TYPES,
            )
            && index_is_loop_binding(index, self.loop_bindings)
            && !receiver_is_mutated_in(receiver, self.body)
        {
            self.found = true;
            return;
        }

        walk_expr(self, expr);
    }
}

/// Whether `index` names one of the loop's bindings, ignoring casts.
///
/// `v.get(i as u32)` over a `range of usize` is the same walk as `v.get(i)`, so
/// the cast is peeled before the binding is resolved.
fn index_is_loop_binding(index: &Expr<'_>, loop_bindings: &[HirId]) -> bool {
    let mut inner = index;
    while let ExprKind::Cast(expr, _) = inner.kind {
        inner = expr;
    }
    inner
        .res_local_id()
        .is_some_and(|id| loop_bindings.contains(&id))
}

/// Whether the receiver of an indexed read is mutated anywhere in `body`.
fn receiver_is_mutated_in(receiver: &Expr<'_>, body: &Expr<'_>) -> bool {
    let Some(target) = receiver.res_local_id() else {
        return false;
    };

    let mut visitor = MutationVisitor {
        target,
        mutated: false,
    };
    visitor.visit_expr(body);
    visitor.mutated
}

/// Searches a loop body for a mutation of one local binding.
struct MutationVisitor {
    target: HirId,
    mutated: bool,
}

impl<'hir> Visitor<'hir> for MutationVisitor {
    fn visit_expr(&mut self, expr: &'hir Expr<'hir>) {
        if self.mutated {
            return;
        }

        match expr.kind {
            // `v.push_back(..)`, `v.remove(..)`, ... take `&mut self`.
            ExprKind::MethodCall(path_segment, receiver, _, _)
                if MUTATION_METHODS.contains(&path_segment.ident.name.as_str())
                    && receiver.res_local_id() == Some(self.target) =>
            {
                self.mutated = true;
                return;
            }
            // `v = other;` replaces the collection the loop reads.
            ExprKind::Assign(lhs, _, _) if lhs.res_local_id() == Some(self.target) => {
                self.mutated = true;
                return;
            }
            _ => {}
        }

        walk_expr(self, expr);
    }
}

#[cfg(test)]
mod tests {
    use super::{HELP, INDEXED_METHODS, MSG, MUTATION_METHODS, SOROBAN_VEC_TYPES};

    /// The suppression rests on this list covering the calls that change a
    /// `Vec`; a shrinking list turns mutated collections into false positives.
    #[test]
    fn mutation_methods_cover_the_documented_growth_and_shrink_calls() {
        for method in [
            "append",
            "clear",
            "insert",
            "pop_back",
            "push_back",
            "remove",
            "set",
            "truncate",
        ] {
            assert!(MUTATION_METHODS.contains(&method), "missing {method}");
        }
        assert!(!MUTATION_METHODS.contains(&"len"));
        assert!(!MUTATION_METHODS.contains(&"get"));
    }

    /// `get` and `get_unchecked` are the two indexed reads the SDK offers;
    /// dropping either would leave the O(n) walk unreported.
    #[test]
    fn indexed_methods_cover_both_read_forms() {
        assert_eq!(INDEXED_METHODS, ["get", "get_unchecked"]);
    }

    /// The type list is an exact SDK definition path, which is what keeps a
    /// user-defined `Vec` from matching.
    #[test]
    fn vec_type_is_pinned_to_the_sdk_definition_path() {
        assert_eq!(SOROBAN_VEC_TYPES, [["soroban_sdk", "vec", "Vec"]]);
    }

    /// The promoted `.stderr` golden quotes both strings, so a reword is a
    /// fixture change and not a free edit.
    #[test]
    fn message_and_help_text_are_pinned() {
        assert_eq!(MSG, "indexing a Soroban Vec in a loop");
        assert_eq!(
            HELP,
            "consider iterating over the collection directly using `.iter()`"
        );
    }
}
