#!/usr/bin/env bash
# Story 21-6 (#760, epic 20 retro B1) — no English-only text matcher in helpers.
#
# A helper under helpers/ is shared by specs whose user may be in any
# language (another spec may have left the shared user in French). It
# selects by id or role; a text matcher accepts EN and FR at least — a
# regex naming both (`/Edit|Modifier/`). A plain string literal holding a
# letter is refused as the text of:
#   getByText(…)  getByLabel(…)  getByPlaceholder(…)  getByTitle(…)
#   getByRole(…, { name: … })    hasText: …
#   toContainText(…)  toHaveText(…)
#   :has-text(…) / text=…  inside a selector string
# A variable or a regex passes (the regex is the author's statement that it
# names both languages; review checks it does). A literal without a letter
# (`"99+"`, `""`) passes. Comment lines (`//`, `*`, `/*`) are ignored.
#
# Usage: tests/e2e/english-literals.sh [root]   (root defaults to this
# directory; exit 1 on a refused literal). Self-test: gates-selftest.sh.
set -euo pipefail
cd "${1:-$(dirname "$0")}"

status=0
while IFS= read -r -d '' f; do
  # Whole file at once (a matcher may span lines); comment lines blanked,
  # line numbers kept. Prints `line: matched text` for each refusal.
  if ! perl -0777 -ne '
    my $src = $_;
    $src =~ s{^([ \t]*(?://|\*|/\*).*)$}{" " x length($1)}gme;
    my $lit = qr{(?:"[^"\n]*[A-Za-z][^"\n]*"|\x27[^\x27\n]*[A-Za-z][^\x27\n]*\x27|`(?:\$\x7b[^\x7d]*\x7d|[^`\$A-Za-z])*[A-Za-z][^`]*`)};
    my $bad = 0;
    while ($src =~ m{(
        (?:getByText|getByLabel|getByPlaceholder|getByTitle|toContainText|toHaveText)\(\s*$lit
      | getByRole\([^;]*?\bname\s*:\s*$lit
      | \bhasText\s*:\s*$lit
      | :has-text\(\s*\\?["\x27][^"\x27\n]*[A-Za-z]
      | ["\x27`]text=(?:\$\x7b[^\x7d]*\x7d|[^"\x27`\n\$A-Za-z])*[A-Za-z]
    )}gx) {
      my $line = 1 + (substr($src, 0, $-[0]) =~ tr/\n//);
      (my $what = $1) =~ s/\s+/ /g;
      print STDERR "English-only text matcher in $ARGV:$line: $what\n";
      $bad = 1;
    }
    exit $bad;
  ' "$f"; then
    echo "  → select by id or role, or match with a regex naming EN and FR (/Edit|Modifier/)" >&2
    status=1
  fi
done < <(find helpers -name '*.ts' -print0 | sort -z)

exit $status
