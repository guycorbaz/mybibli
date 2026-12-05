#!/usr/bin/env bash
#
# #735 — checks scripts/e2e-build-stamp.sh on a throwaway git repository:
# the stamp names the commit of a clean tree, changes with every different
# set of local edits, stays the same for the same edits, and degrades to
# "unknown" outside git. Wired into `_gates.yml` next to
# test-release-version-parser.sh.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# shellcheck source=e2e-build-stamp.sh
source "${ROOT}/scripts/e2e-build-stamp.sh"

fail() {
    echo "::error::test-e2e-build-stamp: $*" >&2
    exit 1
}

repo="${TMP}/repo"
mkdir -p "${repo}"
git -C "${repo}" init -q
git -C "${repo}" config user.email "stamp@test.invalid"
git -C "${repo}" config user.name "stamp test"
printf 'one\n' > "${repo}/a.txt"
printf 'target/\n' > "${repo}/.gitignore"
git -C "${repo}" add a.txt .gitignore
git -C "${repo}" commit -q -m first
head="$(git -C "${repo}" rev-parse HEAD)"

# A clean tree: the commit, nothing else.
[[ "$(build_stamp "${repo}")" == "${head}" ]] || fail "clean tree should stamp ${head}"

# An ignored file changes nothing.
mkdir -p "${repo}/target" && printf 'x' > "${repo}/target/bin"
[[ "$(build_stamp "${repo}")" == "${head}" ]] || fail "an ignored file must not mark the tree dirty"

# A tracked edit: commit + -dirty- + 12 hex.
printf 'two\n' > "${repo}/a.txt"
edit1="$(build_stamp "${repo}")"
[[ "${edit1}" =~ ^${head}-dirty-[0-9a-f]{12}$ ]] || fail "tracked edit stamped '${edit1}'"

# The same edit again: the same stamp (the cached build is reused).
[[ "$(build_stamp "${repo}")" == "${edit1}" ]] || fail "same edit should keep the stamp"

# Another edit: another stamp.
printf 'three\n' > "${repo}/a.txt"
edit2="$(build_stamp "${repo}")"
[[ "${edit2}" != "${edit1}" ]] || fail "a different edit should change the stamp"

# Back to the committed content, plus an untracked file: dirty, and the
# untracked file's content counts.
git -C "${repo}" checkout -q -- a.txt
printf 'new\n' > "${repo}/b.txt"
untracked1="$(build_stamp "${repo}")"
[[ "${untracked1}" =~ ^${head}-dirty- ]] || fail "an untracked file should mark the tree dirty"
printf 'newer\n' > "${repo}/b.txt"
[[ "$(build_stamp "${repo}")" != "${untracked1}" ]] || fail "an untracked file's content should count"

# An untracked directory (a nested worktree, say) and an untracked link do
# not break the stamp: run alone, the script still prints one (review L1).
mkdir -p "${repo}/nested/inner" && printf 'x\n' > "${repo}/nested/inner/f"
git -C "${repo}/nested" init -q
ln -s /nonexistent "${repo}/dangling"
alone="$("${ROOT}/scripts/e2e-build-stamp.sh" "${repo}")" || fail "an untracked directory or link made the script fail"
[[ "${alone}" =~ ^${head}-dirty-[0-9a-f]{12}$ ]] || fail "with a nested repository and a link, stamped '${alone}'"
rm -rf "${repo}/nested" "${repo}/dangling"

# Called from a subdirectory: the same stamp as from the top.
mkdir -p "${repo}/sub"
[[ "$(build_stamp "${repo}/sub")" == "$(build_stamp "${repo}")" ]] || fail "a subdirectory should stamp like the top"

# Outside git: unknown.
mkdir -p "${TMP}/plain"
[[ "$(build_stamp "${TMP}/plain")" == "unknown" ]] || fail "outside git should stamp unknown"

# The script run on its own prints the stamp.
[[ "$("${ROOT}/scripts/e2e-build-stamp.sh" "${repo}")" == "$(build_stamp "${repo}")" ]] ||
    fail "running the script should print the stamp"

# The reset script that sources it at least parses.
bash -n "${ROOT}/scripts/e2e-reset.sh" || fail "scripts/e2e-reset.sh does not parse"

echo "test-e2e-build-stamp: all cases pass"
