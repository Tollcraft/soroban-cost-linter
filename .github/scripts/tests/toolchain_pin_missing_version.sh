#!/usr/bin/env bash
# Tests that validate-toolchain-pins.sh FAILS (exit 1) when a guarded file has
# no nightly toolchain pin, rather than emitting a ::warning and leaving the
# drift guard green. The bug being pinned: `check_nightly_in_file` returned 0 on
# an empty match set, so deleting the pin from action.yml kept CI passing.
#
# Behavioural, not grep-only: each case builds a throwaway copy of the guarded
# files in a temp directory, mutates that copy, and asserts the exit status and
# the annotation the script emits. The repository tree is never modified.
#
# Usage: bash .github/scripts/tests/toolchain_pin_missing_version.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"

pass() { echo "PASS: $1"; }
fail() { echo "FAIL: $1" >&2; exit 1; }

# Mirrors every path the guard reads. A path missing from this list would make
# the throwaway trees fail for the wrong reason, so keep it in step with the
# check_nightly_in_file calls and the workflow loop in that script.
GUARDED_PATHS=(
    rust-toolchain
    action.yml
    docs/integration.md
    templates/github-action.yml
    CONTRIBUTING.md
    README.md
    docs/windows_setup.md
    docs/troubleshooting.md
    .github/workflows/lint.yml
    .github/workflows/publish.yml
    soroban_cost_lints/Cargo.toml
)

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/toolchain_pin_missing.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

# Builds a tree holding only what the guard reads, so a case exercises the
# missing-pin path and nothing else.
new_tree() {
    local tree="$1" path
    mkdir -p "$tree/.github/scripts"
    cp "$REPO_ROOT/.github/scripts/validate-toolchain-pins.sh" "$tree/.github/scripts/"
    for path in "${GUARDED_PATHS[@]}"; do
        [ -f "$REPO_ROOT/$path" ] || fail "guarded file $path is missing from the repository"
        mkdir -p "$tree/$(dirname "$path")"
        cp "$REPO_ROOT/$path" "$tree/$path"
    done
}

# Runs the guard with the tree as cwd (it uses repo-relative paths).
# Sets GUARD_RC and GUARD_OUTPUT.
run_guard() {
    local tree="$1"
    GUARD_RC=0
    GUARD_OUTPUT="$(cd "$tree" && bash .github/scripts/validate-toolchain-pins.sh 2>&1)" || GUARD_RC=$?
}

# Runs the guard with a stand-in curl that returns a canned HTTP status and body.
# The clippy_utils rev check is the only network call the guard makes, and
# api.github.com answers 403 to unauthenticated requests from shared IPs, so
# asserting on the live API would make these cases depend on the rate limit.
stub_guard() {
    local tree="$1" status="$2" body="$3"
    mkdir -p "$tree/bin"
    cat >"$tree/bin/curl" <<'STUB'
#!/usr/bin/env bash
# Writes STUB_BODY to the -o target and STUB_STATUS to stdout, like
# `curl -s -o FILE -w "%{http_code}" URL`.
out=""
args=("$@")
for ((i = 0; i < ${#args[@]}; i++)); do
    [ "${args[$i]}" = "-o" ] && out="${args[$((i + 1))]}"
done
[ -n "$out" ] && printf '%s' "$STUB_BODY" >"$out"
printf '%s' "$STUB_STATUS"
STUB
    chmod +x "$tree/bin/curl"
    GUARD_RC=0
    GUARD_OUTPUT="$(cd "$tree" && PATH="$tree/bin:$PATH" STUB_STATUS="$status" STUB_BODY="$body" \
        bash .github/scripts/validate-toolchain-pins.sh 2>&1)" || GUARD_RC=$?
}

# A tree whose clippy_utils rev cannot exist in rust-lang/rust-clippy.
bad_rev_tree() {
    new_tree "$1"
    sed -E 's/rev = "[0-9a-f]{40}"/rev = "0000000000000000000000000000000000000000"/' \
        "$1/soroban_cost_lints/Cargo.toml" >"$1/soroban_cost_lints/Cargo.toml.tmp"
    mv "$1/soroban_cost_lints/Cargo.toml.tmp" "$1/soroban_cost_lints/Cargo.toml"
    grep -q 'rev = "0000000000000000000000000000000000000000"' "$1/soroban_cost_lints/Cargo.toml" ||
        fail "mutation failed: $1 kept its clippy_utils rev"
}


# Deletes every nightly pin from one guarded file, leaving the file present.
strip_pin() {
    local tree="$1" path="$2"
    sed -E 's/nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}/unpinned/g' "$tree/$path" >"$tree/$path.tmp"
    mv "$tree/$path.tmp" "$tree/$path"
    grep -qE 'nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}' "$tree/$path" &&
        fail "mutation failed: $path still carries a nightly pin"
    return 0
}

# --- Control: an untouched copy of the guarded files must stay green ---

new_tree "$WORK_DIR/pristine"
run_guard "$WORK_DIR/pristine"
if [ "$GUARD_RC" -eq 0 ]; then
    pass "pristine tree exits 0"
else
    fail "pristine tree must pass the guard, got exit $GUARD_RC:
$GUARD_OUTPUT"
fi

# --- A guarded file that lost its pin must fail, not just warn ---

new_tree "$WORK_DIR/missing_action"
strip_pin "$WORK_DIR/missing_action" action.yml
run_guard "$WORK_DIR/missing_action"
if [ "$GUARD_RC" -ne 0 ]; then
    pass "deleting the pin from action.yml exits non-zero ($GUARD_RC)"
else
    fail "validate-toolchain-pins.sh exited 0 with no nightly pin in action.yml:
$GUARD_OUTPUT"
fi
if echo "$GUARD_OUTPUT" | grep -q '^::error file=action.yml::'; then
    pass "::error annotation names action.yml"
else
    fail "expected an '::error file=action.yml::' annotation, got:
$GUARD_OUTPUT"
fi
if echo "$GUARD_OUTPUT" | grep -qi 'no nightly'; then
    pass "error says the pin is missing (not merely different)"
else
    fail "the annotation must state that no nightly pin was found, got:
$GUARD_OUTPUT"
fi

# --- The rule must cover every guarded file, not just the first ---

for target in docs/integration.md templates/github-action.yml CONTRIBUTING.md README.md docs/windows_setup.md docs/troubleshooting.md; do
    name="$(basename "$target" | tr '.' '_')"
    new_tree "$WORK_DIR/missing_$name"
    strip_pin "$WORK_DIR/missing_$name" "$target"
    run_guard "$WORK_DIR/missing_$name"
    if [ "$GUARD_RC" -ne 0 ] && echo "$GUARD_OUTPUT" | grep -q "^::error file=$target::"; then
        pass "deleting the pin from $target exits non-zero ($GUARD_RC)"
    else
        fail "$target must fail the guard with a named ::error annotation (exit $GUARD_RC):
$GUARD_OUTPUT"
    fi
done

# --- A guarded file that is gone entirely must fail ---

new_tree "$WORK_DIR/absent_file"
rm "$WORK_DIR/absent_file/docs/troubleshooting.md"
run_guard "$WORK_DIR/absent_file"
if [ "$GUARD_RC" -ne 0 ]; then
    pass "removing a guarded file exits non-zero ($GUARD_RC)"
else
    fail "validate-toolchain-pins.sh exited 0 with docs/troubleshooting.md removed:
$GUARD_OUTPUT"
fi

# --- A pin that is present but wrong must still fail (pre-existing behaviour) ---

new_tree "$WORK_DIR/stale_pin"
sed -E 's/nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}/nightly-1999-01-01/g' "$WORK_DIR/stale_pin/action.yml" >"$WORK_DIR/stale_pin/action.yml.tmp"
mv "$WORK_DIR/stale_pin/action.yml.tmp" "$WORK_DIR/stale_pin/action.yml"
run_guard "$WORK_DIR/stale_pin"
if [ "$GUARD_RC" -ne 0 ] && echo "$GUARD_OUTPUT" | grep -q 'Mismatch'; then
    pass "a stale nightly is reported as a mismatch and exits non-zero"
else
    fail "a mismatched nightly must still fail with 'Mismatch' (exit $GUARD_RC):
$GUARD_OUTPUT"
fi

# --- An unresolvable clippy_utils rev must fail, but an unreachable API may not ---
# The guard's offline escape hatch is deliberate (shared runner IPs get rate
# limited), so only a rev GitHub says does not exist is a configuration error.

bad_rev_tree "$WORK_DIR/bad_rev"

stub_guard "$WORK_DIR/bad_rev" 404 '{"message":"Not Found"}'
if [ "$GUARD_RC" -ne 0 ] &&
    echo "$GUARD_OUTPUT" | grep -q '^::error file=soroban_cost_lints/Cargo.toml::clippy_utils rev .* does not exist in rust-lang/rust-clippy (HTTP 404)'; then
    pass "GitHub 404 on the rev is a named ::error and exits non-zero ($GUARD_RC)"
else
    fail "an unresolvable clippy_utils rev must fail with its own annotation (exit $GUARD_RC):
$GUARD_OUTPUT"
fi

# The rate-limited path is the one that used to abort: the warning is correct, but
# the script must then finish instead of dying on an empty JSON body.
stub_guard "$WORK_DIR/bad_rev" 403 '{"message":"API rate limit exceeded for 203.0.113.9."}'
if [ "$GUARD_RC" -eq 0 ] &&
    echo "$GUARD_OUTPUT" | grep -q '^::warning file=soroban_cost_lints/Cargo.toml::Could not verify' &&
    echo "$GUARD_OUTPUT" | grep -q '^All toolchain pin checks passed\.$'; then
    pass "a rate-limited API warns, skips the date check and exits 0"
else
    fail "HTTP 403 must skip the date check with a warning and still finish green (exit $GUARD_RC):
$GUARD_OUTPUT"
fi

stub_guard "$WORK_DIR/bad_rev" 000 ''
if [ "$GUARD_RC" -eq 0 ] &&
    echo "$GUARD_OUTPUT" | grep -q '(HTTP 000); skipping date check'; then
    pass "a curl that returns no status (000) is skipped and exits 0"
else
    fail "a zero HTTP status must be skipped with the same warning (exit $GUARD_RC):
$GUARD_OUTPUT"
fi

# --- A rev GitHub does have must still be date-checked, both ways ---
# The dates are derived from rust-toolchain so a nightly bump does not break them.

NIGHTLY_PIN=$(sed -n 's/^channel = "\(nightly-[0-9]\{4\}-[0-9]\{2\}-[0-9]\{2\}\)"$/\1/p' \
    "$REPO_ROOT/rust-toolchain")
NIGHTLY_DATE=${NIGHTLY_PIN#nightly-}
STALE_DATE=$(python3 -c "import datetime,sys; print((datetime.date.fromisoformat(sys.argv[1])+datetime.timedelta(days=30)).isoformat())" "$NIGHTLY_DATE")

stub_guard "$WORK_DIR/pristine" 200 "{\"commit\":{\"committer\":{\"date\":\"${NIGHTLY_DATE}T12:30:00Z\"}}}"
if [ "$GUARD_RC" -eq 0 ] && echo "$GUARD_OUTPUT" | grep -q 'is within 3 days of nightly'; then
    pass "a rev from the nightly date is accepted"
else
    fail "a current rev must be accepted by the date check (exit $GUARD_RC):
$GUARD_OUTPUT"
fi

stub_guard "$WORK_DIR/pristine" 200 "{\"commit\":{\"committer\":{\"date\":\"${STALE_DATE}T12:30:00Z\"}}}"
if [ "$GUARD_RC" -ne 0 ] && echo "$GUARD_OUTPUT" | grep -q 'days away from nightly'; then
    pass "a rev 30 days away from the nightly fails the drift check ($GUARD_RC)"
else
    fail "a stale rev must trip the drift check (exit $GUARD_RC):
$GUARD_OUTPUT"
fi

stub_guard "$WORK_DIR/pristine" 200 'not json at all'
if [ "$GUARD_RC" -ne 0 ] &&
    echo "$GUARD_OUTPUT" | grep -q '^::error file=soroban_cost_lints/Cargo.toml::Invalid or unreachable clippy_utils rev'; then
    pass "an unparseable 200 body is an error, not a silent pass ($GUARD_RC)"
else
    fail "a body with no commit date must fail with the invalid-rev error (exit $GUARD_RC):
$GUARD_OUTPUT"
fi

# --- The offline fallback must not fabricate a passing comparison ---

if grep -q 'RESPONSE="{\\"commit' "$REPO_ROOT/.github/scripts/validate-toolchain-pins.sh"; then
    fail "the guard still substitutes a synthetic commit date when the API fails"
else
    pass "the guard no longer invents a commit date on API failure"
fi
if grep -q 'T00:00:00Z' "$REPO_ROOT/.github/scripts/validate-toolchain-pins.sh"; then
    fail "the guard still seeds the date check with a synthetic midnight nightly date"
else
    pass "the nightly pin is not reused as a stand-in commit date"
fi

echo "All toolchain_pin_missing_version checks passed."
