#!/usr/bin/env bash
# Tests that validate-toolchain-pins.sh still completes its clippy_utils date check
# when neither jq nor python3 is installed (#1115).
#
# The script reads commit.committer.date from api.github.com with jq, falls back to
# python3, and falls back again to a sed pattern. When the API is unreachable the
# script substitutes a compact placeholder body of its own, so the last tier has to
# parse both that compact shape and a real pretty-printed API response in which
# commit.author (with a different date) appears before commit.committer. A pattern
# that requires `"committer": {` with a space, or that matches line ranges, silently
# yields nothing on the compact body and reports "Invalid or unreachable
# clippy_utils rev" for a rev that is fine.
#
# Each case runs the real script under `env -i` with a PATH holding only the
# utilities it needs, so the fallback tier is the only parser available.
#
# Usage: bash .github/scripts/tests/validate_pins_minimal_env.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
PINS_SCRIPT="$REPO_ROOT/.github/scripts/validate-toolchain-pins.sh"

pass() { echo "PASS: $1"; }
fail() { echo "FAIL: $1" >&2; exit 1; }

[ -f "$PINS_SCRIPT" ] || fail "script under test not found: $PINS_SCRIPT"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

# The external commands validate-toolchain-pins.sh needs, minus jq and python3.
MINBIN="$WORK_DIR/minbin"
mkdir -p "$MINBIN"
for tool in cat cut date grep head sed sort tr; do
    ln -s "$(command -v "$tool")" "$MINBIN/$tool"
done

NIGHTLY_DATE="$(sed -n 's/^channel = "nightly-\([0-9]\{4\}-[0-9]\{2\}-[0-9]\{2\}\)"$/\1/p' "$REPO_ROOT/rust-toolchain")"
[ -n "$NIGHTLY_DATE" ] || fail "could not read the canonical nightly from rust-toolchain"

# Deliberately far from the nightly: if extraction ever reads the author object
# instead of the committer object, the three-day window rejects it and the case
# fails, rather than passing for the wrong reason.
AUTHOR_DATE="2020-01-01"

COMPACT_BODY="$WORK_DIR/compact.json"
printf '{"commit":{"author":{"name":"A","email":"a@example.com","date":"%sT00:00:00Z"},"committer":{"name":"C","email":"c@example.com","date":"%sT00:00:00Z"}}}' \
    "$AUTHOR_DATE" "$NIGHTLY_DATE" > "$COMPACT_BODY"

PRETTY_BODY="$WORK_DIR/pretty.json"
cat > "$PRETTY_BODY" <<EOF
{
  "sha": "0000000000000000000000000000000000000000",
  "commit": {
    "author": {
      "name": "Author Person",
      "email": "author@example.com",
      "date": "${AUTHOR_DATE}T00:00:00Z"
    },
    "committer": {
      "name": "Committer Person",
      "email": "committer@example.com",
      "date": "${NIGHTLY_DATE}T00:00:00Z"
    },
    "message": "fixture body"
  }
}
EOF

# --- Guard against a vacuous run ---------------------------------------------

# Positive control: the sanitized PATH has to be able to run the script at all, or
# the cases below would "pass" by never reaching the parser.
if ! env -i PATH="$MINBIN" "$BASH" -c 'command -v sed >/dev/null 2>&1 && command -v date >/dev/null 2>&1'; then
    fail "the sanitized PATH cannot run the utilities validate-toolchain-pins.sh needs"
fi
pass "sanitized PATH runs the utilities the script needs"

if env -i PATH="$MINBIN" "$BASH" -c 'command -v jq >/dev/null 2>&1 || command -v python3 >/dev/null 2>&1'; then
    fail "the sanitized PATH still exposes jq or python3, so the sed fallback was not exercised"
fi
pass "sanitized PATH hides both jq and python3"

if env -i PATH="$MINBIN" "$BASH" -c 'command -v curl >/dev/null 2>&1'; then
    fail "the sanitized PATH still exposes curl, so the live API could answer the fixture cases"
fi
pass "sanitized PATH hides curl"

# --- Case runner --------------------------------------------------------------

# run_case <name> <fixture|none> : runs the pins script with only $MINBIN available,
# plus a stub curl that returns <fixture> when given.
run_case() {
    local name="$1" fixture="$2"
    local bin="$MINBIN"
    local out="$WORK_DIR/$name.out"
    local rc=0
    if [ "$fixture" != "none" ]; then
        bin="$WORK_DIR/$name-bin"
        mkdir -p "$bin"
        for tool in "$MINBIN"/*; do
            ln -s "$tool" "$bin/$(basename "$tool")"
        done
        # The stub's shebang is an absolute path because the sanitized PATH has no
        # bash in it; `#!/usr/bin/env bash` would make the stub fail to start, and the
        # script would fall through to the placeholder response without ever seeing the
        # fixture — a silently vacuous case.
        cat > "$bin/curl" <<EOF
#!$BASH
target=""
while [ \$# -gt 0 ]; do
    if [ "\$1" = "-o" ]; then target="\$2"; shift 2; else shift; fi
done
[ -n "\$target" ] && cat "$fixture" > "\$target"
printf '200'
EOF
        chmod +x "$bin/curl"
    fi
    ( cd "$REPO_ROOT" && env -i PATH="$bin" "$BASH" "$PINS_SCRIPT" ) > "$out" 2>&1 || rc=$?
    if [ "$rc" -ne 0 ]; then
        sed 's/^/    /' "$out" >&2
        fail "$name: validate-toolchain-pins.sh exited $rc without jq or python3"
    fi
    if grep -qF 'Invalid or unreachable clippy_utils rev' "$out"; then
        sed 's/^/    /' "$out" >&2
        fail "$name: the date check reported an unreachable rev although a committer date was present"
    fi
    # Each case has to reach the branch it is meant to exercise; otherwise the fixture
    # shape is never parsed and the assertion below proves nothing.
    if [ "$fixture" = "none" ]; then
        if ! grep -qF 'skipping date check' "$out"; then
            fail "$name: expected the unreachable-API skip path, but the script read a response"
        fi
        if ! grep -qF 'All toolchain pin checks passed.' "$out"; then
            sed 's/^/    /' "$out" >&2
            fail "$name: expected the guard to skip the date check and finish green"
        fi
    else
        if grep -qF 'skipping date check' "$out"; then
            fail "$name: the stubbed response was not read, so $fixture was never parsed"
        fi
        if ! grep -qF "is within 3 days of nightly ${NIGHTLY_DATE}" "$out"; then
            sed 's/^/    /' "$out" >&2
            fail "$name: expected the ${NIGHTLY_DATE} committer date to be read and accepted"
        fi
    fi
    pass "$name"
}

# No curl at all: the script must warn, skip the date check and still finish green
# without jq or python3 installed.
run_case "no_curl_skips_date_check" none

# A 200 response in the shape api.github.com actually returns.
run_case "stub_curl_pretty_response" "$PRETTY_BODY"

# A 200 response in one line, as a proxy might return.
run_case "stub_curl_compact_response" "$COMPACT_BODY"

echo "All validate_pins_minimal_env checks passed."
