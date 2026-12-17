// compile-flags: --cfg test

// Exemption cases for the `unbounded_recursion` pass: recursion that exists only
// in test code must stay silent, and recursion in production code beside it must
// still be reported.
//
// The `compile-flags` header above is what makes this file different from every
// other `#[cfg(test)]` fixture in this suite: it compiles with `--cfg test`, so
// the test-only items survive into the HIR the lint walks. Without that flag they
// are stripped during expansion, and an exemption with nothing to skip cannot
// fail.

#![allow(dead_code, unused_variables, unused_mut, unused_parens)]

#[cfg(not(test))]
compile_error!("this fixture must be compiled with --cfg test, see the header");

// --- Production code: caller-bounded recursion still reports ------------------

// Direct recursion over a caller-supplied slice: UNBOUNDED -> should warn.
fn walk_slice(items: &[u32]) -> u32 {
    if items.is_empty() {
        return 0;
    }
    items[0] + walk_slice(&items[1..]) //~ WARNING unbounded recursion in contract function
}

// Mutual recursion through a caller-supplied slice: UNBOUNDED -> both call sites
// report, each naming its own cycle.
fn build_tree(items: &[u32]) -> u32 {
    if items.is_empty() {
        return 0;
    }
    widen_tree(items) //~ WARNING unbounded recursion in contract function
}

fn widen_tree(items: &[u32]) -> u32 {
    build_tree(&items[1..]) //~ WARNING unbounded recursion in contract function
}

fn main() {}

// --- Test code: same shapes, none of them reported ---------------------------

// Bounded shapes are not the point here; these three are the unbounded shapes
// above, moved behind `#[cfg(test)]` so only the exemption can silence them.
#[cfg(test)]
fn walk_slice_in_test_fn(items: &[u32]) -> u32 {
    if items.is_empty() {
        return 0;
    }
    items[0] + walk_slice_in_test_fn(&items[1..])
}

#[cfg(test)]
fn build_tree_in_test_fn(items: &[u32]) -> u32 {
    if items.is_empty() {
        return 0;
    }
    widen_tree_in_test_fn(items)
}

#[cfg(test)]
fn widen_tree_in_test_fn(items: &[u32]) -> u32 {
    build_tree_in_test_fn(&items[1..])
}

#[cfg(test)]
mod tests {
    // Exempted by the enclosing `#[cfg(test)]`, not by the `#[test]` attribute.
    fn generate_rows(rows: &[u32], out: &mut Vec<u32>) {
        if rows.is_empty() {
            return;
        }
        out.push(rows[0]);
        generate_rows(&rows[1..], out);
    }

    #[test]
    fn generates_rows() {
        let mut out = Vec::new();
        generate_rows(&[1, 2, 3], &mut out);
        assert_eq!(out, vec![1, 2, 3]);
    }
}
