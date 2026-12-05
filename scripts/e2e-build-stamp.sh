#!/usr/bin/env bash
# Build stamp of a working tree (#735).
#
# Prints the stamp the E2E image is built with (`MYBIBLI_BUILD_SHA`), which
# `/health` then returns in `X-Mybibli-Build`:
#   - a clean tree:        the commit (`git rev-parse HEAD`);
#   - a tree with changes: `<commit>-dirty-<12 hex>`, the hex being the start
#     of a SHA-256 over `git diff HEAD --binary` and the names and contents of
#     the untracked files git does not ignore. The same changes give the same
#     stamp (the cached build is reused); other changes give another one;
#   - no git, or no commit: `unknown`.
#
# Usage:
#     scripts/e2e-build-stamp.sh [directory]     # prints the stamp
#     source scripts/e2e-build-stamp.sh          # defines build_stamp
set -euo pipefail

build_stamp() {
    local root="${1:-.}"
    local head
    if ! head="$(git -C "${root}" rev-parse --verify --quiet HEAD 2>/dev/null)"; then
        echo "unknown"
        return 0
    fi
    if [[ -z "$(git -C "${root}" status --porcelain --untracked-files=normal)" ]]; then
        echo "${head}"
        return 0
    fi
    local top digest
    top="$(git -C "${root}" rev-parse --show-toplevel)"
    # The diff is read raw: no external diff driver, textconv or colour from
    # the user's git config may change what is hashed (#735 review, L2).
    # An untracked entry counts by its name, and by its content only when it
    # is a regular file, by its target when it is a link (a nested worktree
    # counts by its name; `cat` on a directory would fail — review L1).
    digest="$(
        {
            git -C "${top}" diff HEAD --binary --no-ext-diff --no-textconv --no-color
            git -C "${top}" ls-files --others --exclude-standard -z |
                while IFS= read -r -d '' file; do
                    printf '%s\0' "${file}"
                    if [[ -L "${top}/${file}" ]]; then
                        # A link counts by where it points.
                        readlink -- "${top}/${file}" || true
                    elif [[ -f "${top}/${file}" ]]; then
                        cat -- "${top}/${file}"
                    fi
                done
        } | sha256sum | cut -c1-12
    )"
    if [[ ! "${digest}" =~ ^[0-9a-f]{12}$ ]]; then
        echo "unknown"
        return 0
    fi
    echo "${head}-dirty-${digest}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
    build_stamp "${1:-.}"
fi
