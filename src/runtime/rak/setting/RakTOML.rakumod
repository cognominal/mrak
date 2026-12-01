# TOML: the first piece of rak's reader, the subset the irak config file
# needs (rak-plans/features/tem.md#decisions): `[table.headers]`, `key =
# value` with bare, quoted or dotted keys, and values that are strings
# (basic "…" with escapes, literal '…'), integers, booleans, or arrays of
# them, which may span lines. Comments start with `#`. Tables come back as
# Hashes; anything else is a decode error with its line and column.

my class Rakudo::Internals::RakTOML is implementation-detail {
    has str $!text;
    has int $!pos;
    has int $!end;
    has Str $!target;

    submethod BUILD(Str:D :$text, Str:D :$target) {
        $!text   = $text.subst("\r\n", "\n", :g);
        $!end    = nqp::chars($!text);
        $!target = $target;
    }

    method decode(Str:D $text, Str:D $target = 'TOML') {
        self.new(:$text, :$target)!document
    }

    method !fail(Str:D $reason) {
        my $before = nqp::substr($!text, 0, $!pos);
        my $line   = $before.comb("\n").elems + 1;
        my $column = $!pos - ($before.rindex("\n") // -1);
        X::Rak::Format::Decode.new(
          :$!target, :format<toml>, :$reason, :$line, :$column).throw
    }

    method !char() { $!pos < $!end ?? nqp::substr($!text, $!pos, 1) !! '' }

    # Spaces and tabs; with :lines, newlines and comments too.
    method !space(:$lines) {
        loop {
            given self!char {
                when ' ' | "\t" { $!pos++ }
                when "\n"       { last unless $lines; $!pos++ }
                when '#' {
                    $!pos++ while $!pos < $!end && self!char ne "\n";
                    last unless $lines;
                }
                default { last }
            }
        }
    }

    method !document() {
        my %root;
        my $table := %root;
        loop {
            self!space(:lines);
            last if $!pos >= $!end;
            if self!char eq '[' {
                $!pos++;
                self!fail('arrays of tables are not supported') if self!char eq '[';
                self!space;
                my @path = self!key;
                self!space;
                self!fail("expected ']'") unless self!char eq ']';
                $!pos++;
                $table := self!table(%root, @path);
            }
            else {
                my @path = self!key;
                self!space;
                self!fail("expected '='") unless self!char eq '=';
                $!pos++;
                self!space;
                my $value := self!value;
                my $last  := @path.pop;
                my $into  := self!table($table, @path);
                self!fail("duplicate key '$last'") if $into{$last}:exists;
                $into{$last} := $value;
            }
            self!space;
            self!fail('expected the end of the line')
              unless $!pos >= $!end || self!char eq "\n";
        }
        %root
    }

    # The table at a dotted path under another, made as needed.
    method !table($from, @path) is raw {
        my $at := $from;
        for @path -> $k {
            $at{$k} := {} unless $at{$k}:exists;
            self!fail("'$k' is not a table") unless $at{$k} ~~ Associative;
            $at := $at{$k};
        }
        $at
    }

    # A key: dotted parts, each bare or quoted.
    method !key() {
        my @parts;
        loop {
            self!space;
            given self!char {
                when '"' | "'" { @parts.push: self!string }
                default {
                    my $from = $!pos;
                    $!pos++ while self!char ~~ /<[A..Za..z0..9_-]>/;
                    self!fail('expected a key') if $!pos == $from;
                    @parts.push: nqp::substr($!text, $from, $!pos - $from);
                }
            }
            self!space;
            last unless self!char eq '.';
            $!pos++;
        }
        @parts
    }

    method !value() is raw {
        given self!char {
            when '"' | "'" { self!string }
            when '['       { self!array }
            default {
                my $from = $!pos;
                $!pos++ while self!char ~~ /<[A..Za..z0..9_+-]>/;
                my $word = nqp::substr($!text, $from, $!pos - $from);
                $word eq 'true'  ?? True
                  !! $word eq 'false' ?? False
                  !! $word ~~ /^ <[+-]>? [0 | <[1..9]> [_? \d]*] $/
                    ?? $word.subst('_', '', :g).Int
                  !! do { $!pos = $from; self!fail('expected a value') }
            }
        }
    }

    method !array() {
        $!pos++;
        my @a;
        loop {
            self!space(:lines);
            last if self!char eq ']';
            @a.push: self!value;
            self!space(:lines);
            if self!char eq ',' { $!pos++ }
            elsif self!char ne ']' { self!fail("expected ',' or ']'") }
        }
        $!pos++;
        @a
    }

    my %ESCAPE = :b("\b"), :t("\t"), :n("\n"), :f("\f"), :r("\r"),
                 '"' => '"', '\\' => '\\';

    method !string() {
        my $q = self!char;
        $!pos++;
        my $s = '';
        loop {
            my $c = self!char;
            self!fail('unterminated string') if $c eq '' || $c eq "\n";
            $!pos++;
            last if $c eq $q;
            if $c eq '\\' && $q eq '"' {
                my $e = self!char;
                $!pos++;
                if $e eq 'u' | 'U' {
                    my $n    = $e eq 'u' ?? 4 !! 8;
                    my $hex  = nqp::substr($!text, $!pos, $n);
                    self!fail('invalid \\u escape') unless $hex ~~ /^ <xdigit> ** {$n} $/;
                    $s ~= :16($hex).chr;
                    $!pos += $n;
                }
                else {
                    self!fail("invalid escape \\$e") unless %ESCAPE{$e}:exists;
                    $s ~= %ESCAPE{$e};
                }
            }
            else { $s ~= $c }
        }
        $s
    }
}

# vim: expandtab shiftwidth=4
