use std::collections::HashSet;

/// O(1) lookup set for lint names, replacing the linear `.contains()` scan
/// on the static `LINT_NAMES` slice.
pub struct LintNameSet {
    inner: HashSet<&'static str>,
}

impl LintNameSet {
    /// Creates a lookup set from the complete static lint-name list.
    fn from_names(names: &'static [&str]) -> Self {
        let mut inner = HashSet::with_capacity(names.len());
        inner.extend(names.iter().copied());
        Self { inner }
    }

    pub fn contains(&self, name: &str) -> bool {
        self.inner.contains(name)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

/// Build a `LintNameSet` from a static `&[&str]` slice.
///
/// Converts the slice into a `HashSet` so that `contains` checks are O(1)
/// instead of O(n).
pub fn build_lint_name_set(names: &'static [&str]) -> LintNameSet {
    LintNameSet::from_names(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_existing_name() {
        let names: &'static [&str] = &["foo", "bar", "baz"];
        let set = build_lint_name_set(names);
        assert!(set.contains("foo"));
        assert!(set.contains("bar"));
        assert!(set.contains("baz"));
    }

    #[test]
    fn contains_foo_bar_and_rejects_baz() {
        let set = build_lint_name_set(&["foo", "bar"]);
        assert!(set.contains("foo"));
        assert!(set.contains("bar"));
        assert!(!set.contains("baz"));
    }

    #[test]
    fn does_not_contain_missing_name() {
        let names: &'static [&str] = &["foo", "bar"];
        let set = build_lint_name_set(names);
        assert!(!set.contains("qux"));
        assert!(!set.contains(""));
    }

    #[test]
    fn len_matches_input() {
        let names: &'static [&str] = &["a", "b", "c", "d"];
        let set = build_lint_name_set(names);
        assert_eq!(set.len(), 4);
    }

    #[test]
    fn empty_slice_produces_empty_set() {
        let names: &'static [&str] = &[];
        let set = build_lint_name_set(names);
        assert!(set.is_empty());
        assert!(!set.contains("anything"));
    }

    #[test]
    fn duplicates_are_deduplicated() {
        let names: &'static [&str] = &["x", "x", "x"];
        let set = build_lint_name_set(names);
        assert_eq!(set.len(), 1);
        assert!(set.contains("x"));
    }

    #[test]
    fn case_sensitive_lookup() {
        let names: &'static [&str] = &["Foo", "BAR"];
        let set = build_lint_name_set(names);
        assert!(set.contains("Foo"));
        assert!(set.contains("BAR"));
        assert!(!set.contains("foo"));
        assert!(!set.contains("bar"));
    }

    #[test]
    fn is_empty_is_false_once_a_name_is_registered_and_true_without_names() {
        // The boundary call (no arguments) on a set holding one lint name.
        // `tests::lint_names_set_is_built_correctly` in `main.rs` pins the
        // same for the set built from the shipped `LINT_NAMES`.
        assert!(!build_lint_name_set(&["vec_push_in_loop"]).is_empty());
        // A representative set of several names.
        assert!(!build_lint_name_set(&["vec_push_in_loop", "string_concat_in_loop"]).is_empty());
        // `is_empty` reports the contents, not a constant.
        assert!(build_lint_name_set(&[]).is_empty());
    }
}
