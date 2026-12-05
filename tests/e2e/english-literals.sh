#!/usr/bin/env bash
# Story 21-6 (#760, epic 20 retro B1) — no English-only text matcher in helpers.
#
# A helper under helpers/ is shared by specs whose user may be in any
# language (another spec may have left the shared user in French). It
# selects by id or role; a text matcher accepts EN and FR at least — a
# regex naming both (`/Edit|Modifier/`). Refused, as the text of
#   getByText  getByLabel  getByPlaceholder  getByTitle  getByAltText
#   getByRole(…, { name })   hasText   toContainText   toHaveText
# a string literal holding a letter (outside `${…}`), a `new RegExp("…")`
# built from such a string without an alternative (`|`), or an array holding
# such a string; and, inside any string literal, `text=…` or `:has-text(…)`
# with a letter (quoted or not, `>> text=Edit` included). A regex literal, a
# variable, an interpolation (`text=${name}`) or a literal without a letter
# (`"99+"`) passes. Comments (`//`, trailing ones too, and `/* */`) are
# ignored (gate-lib.pl).
#
# Usage: tests/e2e/english-literals.sh [root]   (root defaults to this
# directory; exit 1 on a refused literal, or when helpers/ is missing or
# holds no .ts file). Self-test: gates-selftest.sh.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here}"

if [[ ! -d helpers ]]; then
  echo "english-literals.sh: no helpers/ directory under $(pwd)" >&2
  exit 1
fi
mapfile -d '' files < <(find helpers -name '*.ts' -print0 | sort -z)
if [[ ${#files[@]} -eq 0 ]]; then
  echo "english-literals.sh: no .ts file read under $(pwd)/helpers" >&2
  exit 1
fi

status=0
for f in "${files[@]}"; do
  if ! GATE_LIB="$here/gate-lib.pl" perl -0777 -ne '
    require $ENV{GATE_LIB};
    my $src = strip_source($_);
    my $bad = 0;
    my $refuse = sub {
      my ($pos, $what) = @_;
      $what =~ s/\s+/ /g;
      printf STDERR "English-only text matcher in %s:%d: %s\n", $ARGV, line_of($src, $pos), $what;
      $bad = 1;
    };
    # Letters outside `${…}` and outside escapes (`\\s`, `\\b` of a RegExp source).
    my $letters = sub { my $t = shift; $t =~ s/\$\{[^}]*\}//g; $t =~ s/\\+[A-Za-z]//g; return $t =~ /[A-Za-z]/ };
    my $lit = qr{"((?:[^"\\\n]|\\.)*)"|\x27((?:[^\x27\\\n]|\\.)*)\x27|`((?:[^`\\]|\\.)*)`};
    # The text argument at the start of $rest: refused or not.
    my $arg_bad = sub {
      my $rest = shift;
      if ($rest =~ /\A\s*$lit/) {
        my $t = defined $1 ? $1 : defined $2 ? $2 : $3;
        return $letters->($t);
      }
      if ($rest =~ /\A\s*new\s+RegExp\(\s*$lit/) {
        my $t = defined $1 ? $1 : defined $2 ? $2 : $3;
        (my $plain = $t) =~ s/\$\{[^}]*\}//g;
        return $letters->($t) && $plain !~ /\|/;
      }
      if ($rest =~ /\A\s*\[([^\]]*)\]/) {
        my $items = $1;
        while ($items =~ /$lit/g) {
          my $t = defined $1 ? $1 : defined $2 ? $2 : $3;
          return 1 if $letters->($t);
        }
      }
      return 0;
    };
    while ($src =~ /\b(getByText|getByLabel|getByPlaceholder|getByTitle|getByAltText|toContainText|toHaveText)\(/g) {
      my ($at, $name) = ($-[0], $1);
      my $rest = substr($src, $+[0], 300);
      $refuse->($at, "$name(" . substr($rest, 0, 60)) if $arg_bad->($rest);
    }
    while ($src =~ /\bgetByRole\(([^;]*?)\bname\s*:/g) {
      my $at = $-[0];
      my $rest = substr($src, $+[0], 300);
      $refuse->($at, "getByRole(… name: " . substr($rest, 0, 60)) if $arg_bad->($rest);
      pos($src) = $+[0];
    }
    while ($src =~ /\bhasText\s*:/g) {
      my $at = $-[0];
      my $rest = substr($src, $+[0], 300);
      $refuse->($at, "hasText: " . substr($rest, 0, 60)) if $arg_bad->($rest);
    }
    # Selector engines inside any string literal.
    while ($src =~ /$lit/g) {
      my ($at, $t) = ($-[0], defined $1 ? $1 : defined $2 ? $2 : $3);
      if ($t =~ /(?:\A|[\s>,(])text=((?:\$\{[^}]*\}|[^\$])*)/ && $letters->($1)) {
        $refuse->($at, "selector $t");
      } elsif ($t =~ /:has-text\(((?:\$\{[^}]*\}|[^)\$])*)\)/ && $letters->($1)) {
        $refuse->($at, "selector $t");
      }
    }
    exit $bad;
  ' "$f"; then
    echo "  → select by id or role, or match with a regex naming EN and FR (/Edit|Modifier/)" >&2
    status=1
  fi
done

exit $status
