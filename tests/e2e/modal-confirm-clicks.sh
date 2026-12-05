#!/usr/bin/env bash
# Story 21-6 (#723) — a modal's Confirm is clicked through `confirmModal`.
#
# A UX-DR8 modal is swapped in by HTMX, which wires its form in a settle task
# ~20 ms later; a Confirm clicked before is a native GET submit that reloads
# the page and does nothing. `confirmModal` / `confirmAdminModal`
# (helpers/modal.ts) wait for the wiring, then click. This gate refuses, in
# specs and helpers (modal.ts aside), an activation — `.click(`,
# `.dblclick(`, `.press(`, `.tap(`, `.dispatchEvent(` — of a Confirm:
#   - in a statement naming `data-modal-confirm`, or naming a constant whose
#     string holds it (`page.locator(CONFIRM).click()`);
#   - on a name bound to such a locator (`const confirm = dialog.locator(
#     "[data-modal-confirm]"); … confirm.press("Enter")`);
#   - of the submit button of an `#admin-modal-slot` modal (Pattern B), named
#     in the statement or through a name bound to that dialog
#     (`const modal = page.locator("#admin-modal-slot dialog[open]"); …
#     modal.locator('button[type="submit"]').click()`).
# A use refers to the nearest binding of its name above it, so a name reused
# for another button later in the file is not a Confirm. Comments and regex
# bodies are ignored (gate-lib.pl).
#
# Usage: tests/e2e/modal-confirm-clicks.sh [root]   (root defaults to this
# directory; exit 1 on a bare activation, or when specs/ or helpers/ is
# missing or no .ts file is read). Self-test: gates-selftest.sh.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here}"

for d in specs helpers; do
  if [[ ! -d $d ]]; then
    echo "modal-confirm-clicks.sh: no $d/ directory under $(pwd)" >&2
    exit 1
  fi
done
mapfile -d '' files < <(find specs helpers -name '*.ts' ! -path helpers/modal.ts -print0 | sort -z)
if [[ ${#files[@]} -eq 0 ]]; then
  echo "modal-confirm-clicks.sh: no .ts file read under $(pwd)" >&2
  exit 1
fi

status=0
for f in "${files[@]}"; do
  if ! GATE_LIB="$here/gate-lib.pl" perl -0777 -ne '
    require $ENV{GATE_LIB};
    my $src = strip_source($_);
    my $act = qr/\.(?:click|dblclick|press|tap|dispatchEvent)\(/;
    my $submit = qr/type=\\?["\x27]?submit/;
    # Statements (split on `;`) with their offsets.
    my (@stmts, $pos);
    $pos = 0;
    for my $s (split /;/, $src, -1) {
      push @stmts, [$s, $pos];
      $pos += length($s) + 1;
    }
    # Bindings in order: name => list of [offset, kind] (kind: confirm,
    # selector, admin, other).
    my %bind;
    my $kind_at = sub {
      my ($name, $at) = @_;
      my $k = "none";
      for my $b (@{ $bind{$name} || [] }) { $k = $b->[1] if $b->[0] < $at }
      return $k;
    };
    my $names_confirm = sub {
      my ($s, $at) = @_;
      return 1 if $s =~ /data-modal-confirm/;
      return 1 if $s =~ /admin-modal-slot/ && $s =~ $submit;
      while ($s =~ /\b([A-Za-z_]\w*)\b/g) {
        my $k = $kind_at->($1, $at);
        return 1 if $k eq "selector";
        return 1 if $k eq "admin" && $s =~ $submit;
      }
      return 0;
    };
    my $bad = 0;
    for (@stmts) {
      my ($s, $at) = @$_;
      my $named = $names_confirm->($s, $at);
      if ($s =~ /\b(?:const|let|var)\s+([A-Za-z_]\w*)\s*(?::[^=]*)?=\s*(.*)\z/s) {
        my ($name, $rhs) = ($1, $2);
        my $kind =
            $rhs =~ /\A\s*["\x27`][^"\x27`]*data-modal-confirm/ ? "selector"
          : $rhs =~ /\A\s*["\x27`][^"\x27`]*admin-modal-slot/ && $rhs !~ $submit ? "adminsel"
          : ($named && $rhs !~ $act) ? "confirm"
          : ($rhs =~ /admin-modal-slot/ && $rhs !~ $submit) ? "admin"
          : (grep { $kind_at->($_, $at) eq "admin" } ($rhs =~ /\b([A-Za-z_]\w*)\b/g)) && $rhs !~ $submit ? "admin"
          : "other";
        push @{ $bind{$name} }, [$at, $kind];
        # A constant holding the admin dialog selector makes its locators admin dialogs.
        if ($kind eq "adminsel") { $bind{$name}[-1][1] = "admin" }
      }
      if ($named && $s =~ $act) {
        printf STDERR "bare Confirm activation in %s:%d\n", $ARGV, line_of($src, $at + length(($s =~ /\A(\s*)/)[0]));
        $bad = 1;
        next;
      }
      while ($s =~ /\b([A-Za-z_]\w*)\s*$act/g) {
        if ($kind_at->($1, $at + $-[0]) eq "confirm") {
          printf STDERR "bare Confirm activation in %s:%d (%s is a Confirm locator)\n",
            $ARGV, line_of($src, $at + $-[0]), $1;
          $bad = 1;
        }
      }
    }
    exit $bad;
  ' "$f"; then
    echo "  → confirm with confirmModal(page[, dialog]) / confirmAdminModal(page) from helpers/modal.ts" >&2
    status=1
  fi
done

exit $status
