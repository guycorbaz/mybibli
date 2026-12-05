# Story 21-6 — shared by the E2E grep gates (english-literals.sh,
# modal-confirm-clicks.sh): read a TypeScript file with its comments and
# regex-literal bodies blanked.
#
# `strip_source($text)` returns the text with the same length and the same
# newlines (line numbers stay true): `//` and `/* */` comments, and the body
# of every regex literal (`/…/flags`, delimiters kept), become spaces. String
# literals ('…', "…", `…`) are kept as they are. A regex literal is told from
# a division by the character before it (an operator, an opening bracket, a
# comma, the start of the text or `return`). Blanking regex bodies keeps a
# quote inside one (`/Nom d'utilisateur/`) from being read as a string.
use strict;
use warnings;

sub strip_source {
    my ($src) = @_;
    my @c = split //, $src;
    my $n = @c;
    my $out = '';
    my $i = 0;
    my $prev = '';    # last significant (non-space) character outside comments
    my $blank = sub { my $ch = shift; return $ch eq "\n" ? "\n" : ' ' };
    while ($i < $n) {
        my $ch = $c[$i];
        my $nx = $i + 1 < $n ? $c[$i + 1] : '';
        if ($ch eq '/' && $nx eq '/') {
            while ($i < $n && $c[$i] ne "\n") { $out .= ' '; $i++ }
            next;
        }
        if ($ch eq '/' && $nx eq '*') {
            $out .= '  ';
            $i += 2;
            while ($i < $n && !($c[$i] eq '*' && $i + 1 < $n && $c[$i + 1] eq '/')) {
                $out .= $blank->($c[$i]);
                $i++;
            }
            if ($i < $n) { $out .= '  '; $i += 2 }
            next;
        }
        if ($ch eq '"' || $ch eq "'" || $ch eq '`') {
            my $q = $ch;
            $out .= $ch;
            $i++;
            while ($i < $n && $c[$i] ne $q) {
                last if $q ne '`' && $c[$i] eq "\n";
                if ($c[$i] eq '\\' && $i + 1 < $n) { $out .= $c[$i] . $c[$i + 1]; $i += 2; next }
                $out .= $c[$i];
                $i++;
            }
            if ($i < $n && $c[$i] eq $q) { $out .= $q; $i++ }
            $prev = $q;
            next;
        }
        if ($ch eq '/') {
            my $tail = substr($out, -7);
            if ($prev eq '' || $prev =~ /[(,=:\[!&|?{};+\-*%<>~^]/ || $tail =~ /\breturn\s*$/) {
                # A regex literal: blank its body.
                $out .= '/';
                $i++;
                my $class = 0;
                while ($i < $n && $c[$i] ne "\n") {
                    if ($c[$i] eq '\\' && $i + 1 < $n) { $out .= '  '; $i += 2; next }
                    if ($c[$i] eq '[') { $class = 1 }
                    elsif ($c[$i] eq ']') { $class = 0 }
                    elsif ($c[$i] eq '/' && !$class) { last }
                    $out .= ' ';
                    $i++;
                }
                if ($i < $n && $c[$i] eq '/') { $out .= '/'; $i++ }
                $prev = '/';
                next;
            }
        }
        $out .= $ch;
        $prev = $ch unless $ch =~ /\s/;
        $i++;
    }
    return $out;
}

# 1-based line number of byte offset `$pos` in `$text`.
sub line_of {
    my ($text, $pos) = @_;
    return 1 + (substr($text, 0, $pos) =~ tr/\n//);
}

1;
