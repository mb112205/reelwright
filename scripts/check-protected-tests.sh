#!/usr/bin/env bash
# Fails a pull request that modifies, deletes or renames protected test files
# (or the files that enforce this rule) unless the project owner has approved it
# by adding the "owner-approved-tests" label. Adding new files is allowed:
# new tests can only make the suite stricter.
#
# Usage: check-protected-tests.sh <base-ref>
# Env:   OWNER_APPROVED=true when the approval label is present.
set -euo pipefail

base="${1:?usage: check-protected-tests.sh <base-ref>}"

protected=(
  tests/acceptance
  tests/golden
  tests/thresholds
  scripts/check-protected-tests.sh
  .github/CODEOWNERS
  .github/workflows/ci.yml
)

changes="$(git diff --name-status --find-renames "${base}...HEAD" -- "${protected[@]}" | grep -Ev '^A' || true)"

if [[ -z "${changes}" ]]; then
  echo "Protected tests: no modifications, deletions or renames."
  exit 0
fi

echo "Protected files changed (M = modified, D = deleted, R = renamed):"
echo "${changes}"

if [[ "${OWNER_APPROVED:-false}" == "true" ]]; then
  echo "Owner approval label present: allowed."
  exit 0
fi

echo
echo "These files define what 'correct' means and need the project owner's approval."
echo "The owner reviews the change and adds the 'owner-approved-tests' label to proceed."
exit 1
