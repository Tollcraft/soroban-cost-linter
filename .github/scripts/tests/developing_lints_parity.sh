#!/usr/bin/env bash
# Tests that the pre-pull-request checklist in DEVELOPING_LINTS.md is the same set of
# commands CI runs (#1114).
#
# The guide is what a contributor adding a lint follows, so a gate that exists in
# .github/workflows/lint.yml but not in the guide is a gate that gets discovered as a
# red check after the push. The expectation here is read from the workflow, the guide,
# CONTRIBUTING.md and the Makefile rather than restated in the test, so adding a gate
# to CI forces the same edit in all four places.
#
# Usage: bash .github/scripts/tests/developing_lints_parity.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
GUIDE="$REPO_ROOT/DEVELOPING_LINTS.md"
CONTRIBUTING="$REPO_ROOT/CONTRIBUTING.md"
WORKFLOW="$REPO_ROOT/.github/workflows/lint.yml"
MAKEFILE="$REPO_ROOT/Makefile"

pass() { echo "PASS: $1"; }
fail() { echo "FAIL: $1" >&2; exit 1; }

for file in "$GUIDE" "$CONTRIBUTING" "$WORKFLOW" "$MAKEFILE"; do
    [ -f "$file" ] || fail "expected file not found: $file"
done

# The gates, each of which is asserted against the workflow below rather than trusted
# from prose.
GATES=(
    'bash .github/scripts/validate-toolchain-pins.sh'
    'cargo fmt --all -- --check'
    'cargo clippy --workspace --all-targets -- -D warnings'
    'cargo test --workspace'
    'cargo run -p generate-lint-docs -- --check'
)

GUIDE_HEADING='## 5. Run the complete checks'
CONTRIBUTING_HEADING='### 4. Code Quality Standards'
CONTRIBUTING_NEXT='### 4.1 Security and Policy Checks'

# first_fenced_block <file> <heading> : the contents of the first ``` block that
# starts after the heading, with leading indentation removed.
first_fenced_block() {
    awk -v start="$2" '
        index($0, start) { in_section = 1; next }
        !in_section { next }
        /^[[:space:]]*```/ { blocks++; if (blocks > 2) exit; next }
        blocks == 1 { sub(/^[[:space:]]+/, ""); if (length($0)) print }
    ' "$1"
}

# section_fenced_blocks <file> <heading> <stop heading> : every command line inside
# fences in the section.
section_fenced_blocks() {
    awk -v start="$2" -v stop="$3" '
        index($0, start) { in_section = 1; next }
        in_section && index($0, stop) { exit }
        !in_section { next }
        /^[[:space:]]*```/ { in_fence = !in_fence; next }
        in_fence { sub(/^[[:space:]]+/, ""); if (length($0)) print }
    ' "$1"
}

# --- Every gate is a real CI step ---------------------------------------------

for gate in "${GATES[@]}"; do
    if grep -qF "$gate" "$WORKFLOW"; then
        pass "gate is run by lint.yml: $gate"
    else
        fail "lint.yml does not run '$gate'; the expected gate set is stale"
    fi
done

if grep -qF 'bash .github/scripts/validate-toolchain-pins.sh' "$WORKFLOW"; then
    pass "the toolchain-pin guard is a CI step"
else
    fail "lint.yml must run the toolchain-pin guard"
fi

# --- The guide's required-check list is exactly the gate set ------------------

guide_block="$(first_fenced_block "$GUIDE" "$GUIDE_HEADING")"
[ -n "$guide_block" ] || fail "DEVELOPING_LINTS.md has no code block under '$GUIDE_HEADING'"

for gate in "${GATES[@]}"; do
    if printf '%s\n' "$guide_block" | grep -qxF "$gate"; then
        pass "DEVELOPING_LINTS.md section 5 lists: $gate"
    else
        fail "DEVELOPING_LINTS.md section 5 omits '$gate', which lint.yml runs"
    fi
done

# An extra line means the guide presents something that is not a required gate as if
# it were, which costs a contributor time chasing a check CI never runs.
while IFS= read -r line; do
    known=0
    for gate in "${GATES[@]}"; do
        [ "$line" = "$gate" ] && known=1 && break
    done
    if [ "$known" -eq 0 ]; then
        fail "DEVELOPING_LINTS.md section 5 lists '$line', which is not a gate lint.yml runs"
    fi
done <<< "$guide_block"
pass "DEVELOPING_LINTS.md section 5 lists no command CI does not run"

# --- CONTRIBUTING.md agrees ---------------------------------------------------

contrib_commands="$(section_fenced_blocks "$CONTRIBUTING" "$CONTRIBUTING_HEADING" "$CONTRIBUTING_NEXT")"
[ -n "$contrib_commands" ] || fail "CONTRIBUTING.md has no code blocks under '$CONTRIBUTING_HEADING'"

for gate in "${GATES[@]}"; do
    if printf '%s\n' "$contrib_commands" | grep -qxF "$gate"; then
        pass "CONTRIBUTING.md section 4 lists: $gate"
    else
        fail "CONTRIBUTING.md section 4 omits '$gate'"
    fi
done

# make check is the documented shortcut for the same set, so it must not drift either.
if grep -qxF 'make check' <<< "$contrib_commands"; then
    pass "CONTRIBUTING.md section 4 offers 'make check' as the one-command form"
else
    fail "CONTRIBUTING.md section 4 must document 'make check' alongside the individual gates"
fi

check_line="$(grep -E '^check:' "$MAKEFILE" | head -n 1)"
[ -n "$check_line" ] || fail "the Makefile has no 'check' target"
for target in check-pins fmt-check lint test check-docs; do
    case " $check_line " in
        *" $target "*)
            pass "make check runs $target"
            ;;
        *)
            fail "the 'check' target does not depend on $target: $check_line"
            ;;
    esac
done

echo "All developing_lints_parity checks passed."
