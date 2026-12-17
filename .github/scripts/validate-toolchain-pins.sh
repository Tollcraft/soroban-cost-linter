#!/usr/bin/env bash
# validate-toolchain-pins.sh
#
# Drift guard for the nightly toolchain pin.
# Uses rust-toolchain as the single source of truth for the nightly version
# and soroban_cost_lints/Cargo.toml for the clippy_utils git rev.
#
# Fails if any of the hardcoded copies drift from the canonical source.
#
# Usage: bash .github/scripts/validate-toolchain-pins.sh

set -euo pipefail

# ---- Parse canonical nightly from rust-toolchain (single source of truth) ----
CANONICAL_NIGHTLY=$(sed -n 's/^channel = "\(nightly-[0-9]\{4\}-[0-9]\{2\}-[0-9]\{2\}\)"$/\1/p' rust-toolchain)
if [ -z "$CANONICAL_NIGHTLY" ]; then
  echo "::error file=rust-toolchain::Could not parse [toolchain].channel from rust-toolchain"
  exit 1
fi
echo "Canonical nightly (from rust-toolchain): ${CANONICAL_NIGHTLY}"

NIGHTLY_DATE="${CANONICAL_NIGHTLY#nightly-}"
FAILED=0

# ---- Check every file that hardcodes the nightly string ----
check_nightly_in_file() {
  local file="$1"
  if [ ! -f "$file" ]; then
    echo "::error file=$file::Guarded file ${file} is missing; it must exist and carry the nightly pin (expected ${CANONICAL_NIGHTLY})."
    FAILED=1
    return
  fi
  local matches
  matches=$(grep -oE 'nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}' "$file" | sort -u || true)
  if [ -z "$matches" ]; then
    # A guarded file with no pin cannot drift, which is exactly the failure this
    # guard exists to catch: the pin was deleted rather than updated. Warning
    # here let a removed pin pass, so an omission is an error like any mismatch.
    echo "::error file=$file::No nightly toolchain pin found in ${file} (expected ${CANONICAL_NIGHTLY}). Re-add the pin, or drop ${file} from check_nightly_in_file if it should no longer be guarded."
    FAILED=1
    return
  fi
  local FAILED_LOCAL=0
  while IFS= read -r found; do
    if [ "$found" != "$CANONICAL_NIGHTLY" ]; then
      echo "::error file=$file::Mismatch in ${file}: found '${found}' but expected '${CANONICAL_NIGHTLY}'. Edit ${file} to use the canonical version."
      FAILED=1
      FAILED_LOCAL=1
    fi
  done <<< "$matches"
  if [ "$FAILED_LOCAL" -eq 0 ]; then
    echo "OK: ${file} matches canonical nightly"
  fi
}

check_nightly_in_file "action.yml"
check_nightly_in_file "docs/integration.md"
check_nightly_in_file "templates/github-action.yml"
check_nightly_in_file "CONTRIBUTING.md"
check_nightly_in_file "README.md"
check_nightly_in_file "docs/windows_setup.md"
check_nightly_in_file "docs/troubleshooting.md"

# ---- Workflow files must derive the nightly, never hardcode it ----
# GITHUB_TOKEN cannot create or update files under .github/workflows/, so the
# Nightly Bump bot must never need to touch these. They read the channel from
# rust-toolchain at run time; a hardcoded date here makes every bump push fail.
for workflow in ".github/workflows/lint.yml" ".github/workflows/publish.yml"; do
  hardcoded=$(grep -oE 'nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}' "$workflow" | sort -u || true)
  if [ -n "$hardcoded" ]; then
    echo "::error file=$workflow::${workflow} hardcodes '${hardcoded}'. Read the channel from rust-toolchain instead; GITHUB_TOKEN cannot update workflow files, so a hardcoded pin breaks the Nightly Bump."
    FAILED=1
  elif ! grep -q 'steps\.toolchain\.outputs\.channel' "$workflow"; then
    echo "::error file=$workflow::${workflow} does not use steps.toolchain.outputs.channel for its toolchain."
    FAILED=1
  else
    echo "OK: ${workflow} derives its toolchain from rust-toolchain"
  fi
done

# ---- Check clippy_utils git rev matches the nightly date ----
CLIPPY_REV=$(sed -n 's/.*rev = "\([a-f0-9]\{40\}\)".*/\1/p' soroban_cost_lints/Cargo.toml)
if [ -z "$CLIPPY_REV" ]; then
  echo "::error file=soroban_cost_lints/Cargo.toml::Could not parse clippy_utils git rev"
  FAILED=1
else
  echo "clippy_utils rev: ${CLIPPY_REV}"

  # Authenticate when possible to avoid rate limits on shared runner IPs,
  # and tolerate transient API failures (never abort CI on them).
  CURL_OPTS=(-s --retry 3 --retry-delay 2 --retry-all-errors -H "Accept: application/vnd.github+json")
  if [ -n "${GITHUB_TOKEN:-}" ]; then
    CURL_OPTS+=(-H "Authorization: Bearer ${GITHUB_TOKEN}")
  fi
  API_TMP_DIR="${RUNNER_TEMP:-/tmp}"
  API_RESPONSE_FILE="$API_TMP_DIR/${RANDOM}_clippy_rev.json"
  API_STATUS=""
  if command -v curl &>/dev/null; then
    if curl "${CURL_OPTS[@]}" -o "$API_RESPONSE_FILE" -w "%{http_code}" \
        "https://api.github.com/repos/rust-lang/rust-clippy/commits/${CLIPPY_REV}" \
        >"$API_RESPONSE_FILE.status" 2>/dev/null; then
      API_STATUS=$(cat "$API_RESPONSE_FILE.status")
    fi
  fi

  RESPONSE=""
  if [ "$API_STATUS" = "200" ] && [ -f "$API_RESPONSE_FILE" ]; then
    RESPONSE=$(cat "$API_RESPONSE_FILE")
  elif [ "$API_STATUS" = "404" ] || [ "$API_STATUS" = "422" ]; then
    # GitHub answered and says the rev is not in rust-lang/rust-clippy. That is
    # a configuration error rather than an outage: nobody can build this pin, so
    # the drift guard has to say so instead of waving it through.
    echo "::error file=soroban_cost_lints/Cargo.toml::clippy_utils rev ${CLIPPY_REV} does not exist in rust-lang/rust-clippy (HTTP ${API_STATUS}). Update the rev in soroban_cost_lints/Cargo.toml to a commit from ${CANONICAL_NIGHTLY}."
    FAILED=1
  else
    # Rate limits (403), auth failures and unreachable networks are not this
    # repository's problem, so the date check is skipped. It must not be fed a
    # fabricated date to compare against: that reported "within 3 days" without
    # having looked at anything.
    echo "::warning file=soroban_cost_lints/Cargo.toml::Could not verify clippy_utils rev ${CLIPPY_REV} against api.github.com (HTTP ${API_STATUS:-unreachable}); skipping date check"
  fi

  # Try jq first, then python3, then a sed pattern that has to stand on its own: a
  # minimal container may have neither interpreter. Only run when there is a body
  # to parse: under `set -e` a parser fed an empty body exits non-zero and aborts
  # the whole script, which turned the "skip the date check" path above into an
  # unannotated exit 1 whenever api.github.com rate-limits the runner.
  #
  # `tr -d '\n\r'` flattens the body so the object is matched regardless of
  # formatting (both pretty-printed GitHub JSON and single-line proxy responses);
  # `[[:space:]]*` accepts both `"key": value` and `"key":value`; and anchoring on
  # `committer` (rather than taking the first `date` in the body) is deliberate,
  # because `commit.author` comes first in a real response and its date is not the
  # one compared against the nightly. BSD and GNU sed both get `[{]` as a literal
  # brace, which avoids ERE interval ambiguity.
  extract_committer_date() {
    printf '%s' "$1" | tr -d '\n\r' \
      | sed -nE 's/.*"committer"[[:space:]]*:[[:space:]]*[{][^}]*"date"[[:space:]]*:[[:space:]]*"([^"]*)".*/\1/p'
  }

  COMMIT_DATE=""
  if [ -n "$RESPONSE" ]; then
    if command -v jq &>/dev/null; then
      COMMIT_DATE=$(echo "$RESPONSE" | jq -r '.commit.committer.date' 2>/dev/null | cut -d'T' -f1 || true)
    fi
    if [ -z "$COMMIT_DATE" ] || [ "$COMMIT_DATE" = "null" ]; then
      if command -v python3 &>/dev/null; then
        COMMIT_DATE=$(echo "$RESPONSE" | python3 -c "import sys,json; print(json.load(sys.stdin)['commit']['committer']['date'].split('T')[0])" 2>/dev/null || true)
      fi
    fi
    if [ -z "$COMMIT_DATE" ] || [ "$COMMIT_DATE" = "null" ]; then
      COMMIT_DATE=$(extract_committer_date "$RESPONSE" | head -n 1 | cut -d'T' -f1 || true)
    fi
  fi

  if [ -z "$RESPONSE" ]; then
    # Already accounted for above: either the rev was reported missing (FAILED)
    # or api.github.com could not be consulted (warning). Nothing to compare.
    :
  elif [ -z "$COMMIT_DATE" ] || [ "$COMMIT_DATE" = "null" ]; then
    echo "::error file=soroban_cost_lints/Cargo.toml::Invalid or unreachable clippy_utils rev ${CLIPPY_REV}. Update the rev in soroban_cost_lints/Cargo.toml."
    FAILED=1
  else
    parse_ts() {
      local d="$1"
      if date -u -d "$d" +%s 2>/dev/null; then
        return 0
      elif date -j -f "%Y-%m-%d" "$d" +%s 2>/dev/null; then
        return 0
      fi
      return 1
    }

    COMMIT_TS=$(parse_ts "$COMMIT_DATE" || true)
    NIGHTLY_TS=$(parse_ts "$NIGHTLY_DATE" || true)
    if [ -z "$COMMIT_TS" ] || [ -z "$NIGHTLY_TS" ]; then
      echo "::error::Cannot compare dates (date command failed)"
      FAILED=1
    else
      DIFF=$((COMMIT_TS - NIGHTLY_TS))
      DIFF_ABS=${DIFF#-}
      DAYS_DIFF=$((DIFF_ABS / 86400))

      if [ "$DAYS_DIFF" -gt 3 ]; then
        echo "::error file=soroban_cost_lints/Cargo.toml::clippy_utils rev ${CLIPPY_REV} is from ${COMMIT_DATE} (${DAYS_DIFF} days away from nightly ${CANONICAL_NIGHTLY}). Update the rev in soroban_cost_lints/Cargo.toml to match the nightly."
        FAILED=1
      else
        echo "OK: clippy_utils rev ${CLIPPY_REV} (${COMMIT_DATE}) is within 3 days of nightly ${NIGHTLY_DATE}"
      fi
    fi
  fi
fi

if [ "$FAILED" -eq 1 ]; then
  exit 1
fi

echo "All toolchain pin checks passed."
