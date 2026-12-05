#!/usr/bin/env bash
# Story 21-6 (#723) — a modal's Confirm is clicked through `confirmModal`.
#
# A UX-DR8 modal is swapped in by HTMX, which wires its form in a settle task
# ~20 ms later; a Confirm clicked before is a native GET submit that reloads
# the page and does nothing. `confirmModal` (helpers/modal.ts) waits for the
# wiring, then clicks. This gate refuses, in specs and helpers (modal.ts
# aside), a `.click(` in a statement naming `data-modal-confirm`, and a
# `.click(` on a variable bound to such a locator in the same file
# (`const confirm = dialog.locator("[data-modal-confirm]"); … confirm.click()`);
# the same for the submit button of an `#admin-modal-slot` modal (Pattern B,
# `confirmAdminModal`) when the statement names both.
# Comment lines (`//`, `*`, `/*`) are ignored.
#
# Usage: tests/e2e/modal-confirm-clicks.sh [root]   (root defaults to this
# directory; exit 1 on a bare click). Self-test: gates-selftest.sh.
set -euo pipefail
cd "${1:-$(dirname "$0")}"

status=0
while IFS= read -r -d '' f; do
  [[ "$f" == helpers/modal.ts ]] && continue
  if ! perl -0777 -ne '
    my $src = $_;
    $src =~ s{^([ \t]*(?://|\*|/\*).*)$}{" " x length($1)}gme;
    # Statements with their first line number.
    my (@stmts, $pos);
    $pos = 0;
    for my $s (split /;/, $src) {
      my $lead = ($s =~ /^(\s*)/)[0];
      my $line = 1 + (substr($src, 0, $pos + length($lead)) =~ tr/\n//);
      push @stmts, [$s, $line];
      $pos += length($s) + 1;
    }
    my (%bound, $bad);
    for (@stmts) {
      my ($s, $line) = @$_;
      next unless $s =~ /data-modal-confirm|admin-modal-slot[^;]*type=\\?["\x27]submit/;
      if ($s =~ /\.click\(/) {
        print STDERR "bare Confirm click in $ARGV:$line\n";
        $bad = 1;
      } elsif ($s =~ /\b(?:const|let|var)\s+(\w+)\s*=/) {
        $bound{$1} = 1;
      }
    }
    for (@stmts) {
      my ($s, $line) = @$_;
      for my $name (keys %bound) {
        if ($s =~ /\b\Q$name\E\s*\.click\(/) {
          print STDERR "bare Confirm click in $ARGV:$line ($name is a [data-modal-confirm] locator)\n";
          $bad = 1;
        }
      }
    }
    exit($bad ? 1 : 0);
  ' "$f"; then
    echo "  → confirm with confirmModal(page[, dialog]) / confirmAdminModal(page) from helpers/modal.ts" >&2
    status=1
  fi
done < <(find specs helpers -name '*.ts' -print0 | sort -z)

exit $status
