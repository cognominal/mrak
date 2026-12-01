# Tables (rak-plans/features/tables.md): a list of hashes shown as a grid, as
# nushell does, the typed values its cells hold, and the builtins that make a
# nushell-like `ls`: `ls` and the builtin topical commands `RAK-BUILTIN-…`. Settings come from `$*RAK-CONFIG`, which
# uses the names of nushell's `$env.config`.

my class Rakudo::Internals::RakTable { ... }

# A filesize: a number of bytes that shows in metric units (`1.2 MB`).
my class Rakudo::Internals::RakFilesize is Int is implementation-detail {
    method new(Int() $bytes) { nqp::fromI_I(nqp::decont($bytes), self) }
    method Int() { nqp::fromI_I(nqp::decont(self), Int) }
    multi method gist(Rakudo::Internals::RakFilesize:D:) {
        Rakudo::Internals::RakTable.filesize-text(self)
    }
}

# The `table` command's value: the grid as text, with no width limit and no
# colour. Sunk at statement level, or shown by irak, it renders again for the
# terminal it is printed to.
my class Rakudo::Internals::RakTableText is Str is implementation-detail {
    has $!rows;
    has $!width;

    method from-rows(\rows, $width) {
        my $text := Rakudo::Internals::RakTable.render(rows, :width($width // Inf));
        my $self := nqp::box_s(nqp::unbox_s($text), self);
        nqp::bindattr($self, Rakudo::Internals::RakTableText, '$!rows', rows);
        nqp::bindattr($self, Rakudo::Internals::RakTableText, '$!width', $width);
        $self
    }

    method show(:$width, :$color --> Nil) {
        Rakudo::Internals::RakTable.show($!rows, :width($!width // $width), :$color)
    }

    method sink(--> Nil) { self.show }

    method plain() { nqp::box_s(nqp::unbox_s(self), Str) }
}

my class X::Rak::Table is Exception {
    has Str $.command;
    has Str $.reason;
    method message() { "$!command: $!reason" }
}

my class Rakudo::Internals::RakTable is implementation-detail {

    # --- settings -----------------------------------------------------------

    # An ordered hash from pairs; a value that is a list of pairs nests.
    my sub ordered(@pairs) {
        my %h is Hash::Ordered;
        for @pairs -> $p {
            %h{$p.key} = nqp::istype($p.value, List) ?? ordered($p.value) !! $p.value;
        }
        %h
    }

    # The defaults of `$*RAK-CONFIG`, nushell's names and values.
    method default-config() {
        ordered((
          'table' => (mode => 'rounded', index_mode => 'always'),
          'color_config' => (
            header => 'green_bold', row_index => 'green_bold',
            # the shapes a command's help is drawn with, as nushell's help
            shape_string => 'green', shape_external => 'cyan',
            shape_block => 'blue_bold', shape_internalcall => 'cyan_bold',
            shape_flag => 'blue_bold', shape_globpattern => 'cyan_bold',
            shape_pipe => 'purple_bold',
          ),
          'filesize' => (unit => 'metric', precision => 1),
          'datetime_format' => (normal => Any, table => Any),
          'commands' => Rakudo::Internals::RakCatalog.load,
        ))
    }

    # A setting, by its path; the default when it is missing or unset.
    method setting(*@path) {
        my $c := (try $*RAK-CONFIG) // Nil;
        for @path -> $k {
            last unless nqp::isconcrete($c) && nqp::istype($c, Associative);
            $c := $c.AT-KEY($k);
        }
        nqp::isconcrete($c) ?? $c !! Nil
    }

    # --- cells --------------------------------------------------------------

    my constant METRIC = <B kB MB GB TB PB EB>;
    my constant BINARY = <B KiB MiB GiB TiB PiB EiB>;

    method filesize-text(Int:D $bytes --> Str:D) {
        my $unit      = self.setting('filesize', 'unit') // 'metric';
        my $precision = (self.setting('filesize', 'precision') // 1).Int max 0;
        my $n = $bytes.Int;
        my sub show($value, $name) {
            sprintf("%.{$precision}f %s", $value, $name)
        }
        if $unit ne 'metric' && $unit ne 'binary' {
            my $fixed = METRIC.first({ .lc eq $unit.lc })
              // BINARY.first({ .lc eq $unit.lc });
            if $fixed.defined {
                return "$n B" if $fixed eq 'B';
                my $i     = (METRIC.first($fixed, :k) // BINARY.first($fixed, :k));
                my $base  = METRIC.first($fixed, :k).defined ?? 1000 !! 1024;
                return show($n / $base ** $i, $fixed);
            }
            $unit = 'metric';
        }
        my $base  = $unit eq 'binary' ?? 1024 !! 1000;
        my @names = $unit eq 'binary' ?? BINARY !! METRIC;
        return "$n B" if $n.abs < $base;
        my $i = 0;
        my $v = $n;
        while $v.abs >= $base && $i < @names.end { $v /= $base; ++$i }
        show($v, @names[$i])
    }

    # `1day 3hr 46min 40sec`, as nushell shows a duration.
    my constant DURATION-UNITS = (
      wk => 604800_000_000_000, day => 86400_000_000_000, hr => 3600_000_000_000,
      min => 60_000_000_000, sec => 1_000_000_000, ms => 1_000_000, 'µs' => 1_000,
      ns => 1,
    );

    method duration-text(Real:D $seconds --> Str:D) {
        my $ns = ($seconds.Rat * 1_000_000_000).round;
        return '0sec' unless $ns;
        my $sign = $ns < 0 ?? '-' !! '';
        $ns = $ns.abs;
        my @parts;
        for DURATION-UNITS -> $u {
            if $ns >= $u.value {
                @parts.push: ($ns div $u.value) ~ $u.key;
                $ns = $ns % $u.value;
            }
        }
        $sign ~ @parts.join(' ')
    }

    # `10 months ago`, `in 2 hours`, `now`, as nushell's tables show a date.
    method humanize(Real:D $seconds-ago --> Str:D) {
        my $s = $seconds-ago.abs;
        my sub n($v, $one, $many) { $v.round == 1 ?? $one !! "{$v.round} $many" }
        my $text =
             $s < 10       ?? return 'now'
          !! $s < 45       ?? "{$s.round} seconds"
          !! $s < 90       ?? 'a minute'
          !! $s < 45 * 60  ?? n($s / 60, 'a minute', 'minutes')
          !! $s < 90 * 60  ?? 'an hour'
          !! $s < 22 * 3600 ?? n($s / 3600, 'an hour', 'hours')
          !! $s < 36 * 3600 ?? 'a day'
          !! $s < 7 * 86400 ?? n($s / 86400, 'a day', 'days')
          !! $s < 11 * 86400 ?? 'a week'
          !! $s < 26 * 86400 ?? n($s / 604800, 'a week', 'weeks')
          !! $s < 45 * 86400 ?? 'a month'
          !! $s < 320 * 86400 ?? n($s / (30 * 86400), 'a month', 'months')
          !! $s < 548 * 86400 ?? 'a year'
          !! n($s / (365 * 86400), 'a year', 'years');
        $seconds-ago < 0 ?? "in $text" !! "$text ago"
    }

    # A small strftime: the conversions nushell's datetime_format uses most.
    method strftime(DateTime:D $d, Str:D $format --> Str:D) {
        my @days   = <Monday Tuesday Wednesday Thursday Friday Saturday Sunday>;
        my @months = <January February March April May June July August
                      September October November December>;
        my sub z($n, $w = 2) { sprintf(q[%0] ~ $w ~ q[d], $n) }
        my sub offset($sep) {
            my $o = $d.offset;
            ($o < 0 ?? '-' !! '+') ~ z($o.abs div 3600) ~ $sep ~ z($o.abs % 3600 div 60)
        }
        $format.subst(/'%' (<[a..zA..Z%]>) | '%:z'/, -> $m {
            my $c = $m[0].defined ?? ~$m[0] !! ':z';
            given $c {
                when 'Y' { $d.year }
                when 'y' { z($d.year % 100) }
                when 'm' { z($d.month) }
                when 'd' { z($d.day) }
                when 'e' { sprintf('%2d', $d.day) }
                when 'H' { z($d.hour) }
                when 'I' { z(($d.hour + 11) % 12 + 1) }
                when 'p' { $d.hour < 12 ?? 'AM' !! 'PM' }
                when 'M' { z($d.minute) }
                when 'S' { z($d.whole-second) }
                when 'j' { z($d.day-of-year, 3) }
                when 'a' { @days[$d.day-of-week - 1].substr(0, 3) }
                when 'A' { @days[$d.day-of-week - 1] }
                when 'b' { @months[$d.month - 1].substr(0, 3) }
                when 'B' { @months[$d.month - 1] }
                when 'F' { "{$d.year}-{z $d.month}-{z $d.day}" }
                when 'T' { "{z $d.hour}:{z $d.minute}:{z $d.whole-second}" }
                when 's' { $d.posix }
                when 'z' { offset('') }
                when ':z' { offset(':') }
                when '%' { '%' }
                default  { ~$m }
            }
        }, :g)
    }

    method datetime-text(Mu \v, :$table --> Str:D) {
        my $d = nqp::istype(v, Instant) ?? DateTime.new(v).local !! v;
        my $format = self.setting('datetime_format', $table ?? 'table' !! 'normal');
        return self.strftime($d, ~$format) if $format.defined;
        $table
          ?? self.humanize(now - $d.Instant)
          !! self.strftime($d, '%a, %d %b %Y %H:%M:%S %z')
             ~ ' (' ~ self.humanize(now - $d.Instant) ~ ')'
    }

    # The type a cell's colour is chosen by, in nushell's names.
    method cell-type(Mu \v --> Str:D) {
        !nqp::isconcrete(v)                              ?? 'nothing'
          !! nqp::istype(v, Rakudo::Internals::RakFilesize) ?? 'filesize'
          !! nqp::istype(v, Duration)                    ?? 'duration'
          !! nqp::istype(v, DateTime) || nqp::istype(v, Instant) ?? 'datetime'
          !! nqp::istype(v, Bool)                        ?? 'bool'
          !! nqp::istype(v, Int)                         ?? 'int'
          !! nqp::istype(v, Real)                        ?? 'float'
          !! nqp::istype(v, Str)                         ?? 'string'
          !! nqp::istype(v, Map)                         ?? 'record'
          !! nqp::istype(v, Positional)                  ?? 'list'
          !! 'string'
    }

    # How a value shows inside a cell.
    method cell-text(Mu \v --> Str:D) {
        given self.cell-type(v) {
            when 'nothing'  { '' }
            when 'filesize' { self.filesize-text(v) }
            when 'duration' { self.duration-text(v) }
            when 'datetime' { self.datetime-text(v, :table) }
            when 'bool'     { v ?? 'true' !! 'false' }
            when 'record'   { my $n = v.elems; $n == 1 ?? '{1 key}' !! "\{$n keys\}" }
            when 'list'     { my $n = v.elems; $n == 1 ?? '[1 item]' !! "[$n items]" }
            default         { v.Str.subst(/\v+/, ' ', :g) }
        }
    }

    # How irak shows a value that is no table: nushell's forms for durations
    # and dates.
    method value-text(Mu \v) {
        nqp::istype(v, Duration) && nqp::isconcrete(v)
          ?? self.duration-text(v)
          !! (nqp::istype(v, DateTime) || nqp::istype(v, Instant)) && nqp::isconcrete(v)
            ?? self.datetime-text(v)
            !! Nil
    }

    # --- colours ------------------------------------------------------------

    my constant COLOURS = %(
      black => 30, red => 31, green => 32, yellow => 33, blue => 34,
      purple => 35, magenta => 35, cyan => 36, white => 37, default => 39,
      dark_gray => 90, light_gray => 37, light_red => 91, light_green => 92,
      light_yellow => 93, light_blue => 94, light_purple => 95,
      light_magenta => 95, light_cyan => 96,
    );
    my constant ATTRS = %(
      bold => 1, b => 1, dimmed => 2, d => 2, italic => 3, i => 3,
      underline => 4, u => 4, blink => 5, l => 5, reverse => 7, r => 7,
      hidden => 8, h => 8, strike => 9, s => 9,
    );

    my sub rgb(Str() $c, $layer) {
        if $c ~~ /^ '#' (<xdigit>**2) (<xdigit>**2) (<xdigit>**2) $/ {
            return "{$layer};2;{:16(~$0)};{:16(~$1)};{:16(~$2)}";
        }
        my $code = COLOURS{$c.lc} // return Nil;
        $layer == 48 ?? $code + 10 !! $code
    }

    # The SGR codes of a colour as nushell spells it: `green_bold`,
    # `light_cyan`, `{fg: '#ff0000', bg: 'blue', attr: 'bu'}`.
    method sgr(Mu \c --> Str) {
        return Nil unless nqp::isconcrete(c);
        my @codes;
        if nqp::istype(c, Associative) {
            @codes.push: $_ with c<fg> && rgb(c<fg>, 38);
            @codes.push: $_ with c<bg> && rgb(c<bg>, 48);
            @codes.push: ATTRS{$_} // next for (c<attr> // '').comb;
        }
        else {
            my $s = c.Str.lc;
            for ATTRS.keys.grep(*.chars > 1) -> $a {
                if $s.ends-with("_$a") {
                    @codes.push: ATTRS{$a};
                    $s = $s.substr(0, *- ($a.chars + 1));
                    last;
                }
            }
            @codes.unshift: $_ with rgb($s, 38);
        }
        @codes ?? "\e[{@codes.join(';')}m" !! Nil
    }

    # --- help ---------------------------------------------------------------

    # A command's help, laid out and colored as nushell's (nu-engine's
    # documentation.rs): section names in shape_string, flags and parameter
    # names in shape_external, types in shape_block, the examples
    # highlighted by shape. %doc holds
    #   description  search-terms  usage  type (`built-in`)
    #   flags        Lists of short, long, description
    #   parameters   Lists of name, type, description (`...name` for a rest)
    #   io           Pairs of input => output
    #   examples     Pairs of description => code
    method help(%doc, :$color --> Str:D) {
        my sub sgr-of(Str:D $shape, Str:D $default) {
            $color ?? (self.sgr(self.setting('color_config', $shape) // $default) // '')
                   !! ''
        }
        my $reset   = $color ?? "\e[0m"  !! '';
        my $plain   = $color ?? "\e[39m" !! '';
        my $section = sgr-of('shape_string',   'green');
        my $one     = sgr-of('shape_external', 'cyan');
        my $two     = sgr-of('shape_block',    'blue_bold');
        my sub head(Str:D $name) { "$section$name$reset:" }

        my @out = %doc<description>, '';
        @out.push: head('Search terms') ~ " {$one}{%doc<search-terms>.join(', ')}$reset", ''
          if %doc<search-terms>;
        @out.push: head('Usage'), "  > %doc<usage> ";
        if %doc<flags> -> @flags {
            @out.push: '', head('Flags');
            for @flags -> ($short, $long, $desc) {
                @out.push: '  ' ~ ($short ?? "$one-$short$reset" !! '')
                  ~ ($short && $long ?? "$plain,$reset " !! '')
                  ~ ($long ?? "$one--$long$reset" !! '') ~ ": $desc";
            }
        }
        @out.push: '', head('Command Type'), "  > {%doc<type> // 'built-in'}";
        if %doc<parameters> -> @params {
            @out.push: '', head('Parameters');
            for @params -> ($name, $type, $desc) {
                my $rest = $name.starts-with('...') ?? '...' !! '';
                @out.push: "  {$rest}{$one}{$name.substr($rest.chars)}$reset"
                  ~ " <$two$type$reset>: $desc";
            }
        }
        if %doc<io> -> @io {
            @out.push: '', head('Input/output types');
            my @rows = @io.map({ my %r is Hash::Ordered = input => .key, output => .value; %r });
            @out.append: self.render(@rows, :$color).lines.map({ "  $_" });
        }
        if %doc<examples> -> @examples {
            @out.push: '', head('Examples');
            for @examples {
                @out.push: "  {.key}", "  > {self!highlight-example(.value, :$color)}", '';
            }
        }
        @out.join("\n").subst(/\n+ $/, '') ~ "\n"
    }

    # An example as nushell highlights it, by shape: the command, its flags,
    # its arguments, the pipes between commands.
    method !highlight-example(Str:D $code, :$color --> Str:D) {
        return $code unless $color;
        my sub paint(Str:D $text, Str:D $shape, Str:D $default) {
            (self.sgr(self.setting('color_config', $shape) // $default) // '')
              ~ $text ~ "\e[0m"
        }
        my $command = True;
        $code.split(/\s+/, :skip-empty).map({
            when '|'               { $command = True; paint($_, 'shape_pipe', 'purple_bold') }
            when $command          { $command = False; paint($_, 'shape_internalcall', 'cyan_bold') }
            when /^ '-' <[\w-]> /  { paint($_, 'shape_flag', 'blue_bold') }
            default                { paint($_, 'shape_globpattern', 'cyan_bold') }
        }).join(' ')
    }

    # --- the grid -----------------------------------------------------------

    # A table: a non-empty list whose elements are all hashes.
    method is-table(Mu \v --> Bool:D) {
        so nqp::isconcrete(v) && nqp::istype(v, Positional) && !nqp::istype(v, Map)
          && nqp::isconcrete(my $n := (try v.elems)) && $n > 0
          && v.list.first({
                 nqp::not_i(nqp::isconcrete($_)) || nqp::not_i(nqp::istype($_, Map))
                   || nqp::istype($_, Pair)
             }) === Nil
    }

    # The columns: the union of the rows' keys, in first-seen order. A plain
    # Hash has no order: its keys come sorted.
    method columns(@rows) {
        my %seen;
        my @columns;
        for @rows -> $row {
            for (nqp::istype($row, Hash::Ordered) ?? $row.keys !! $row.keys.sort) -> $k {
                @columns.push($k) unless %seen{$k}++;
            }
        }
        @columns
    }

    my constant MODES = %(
      #          top           middle        bottom        vertical  outer
      rounded => [<╭ ─ ┬ ╮>, <├ ─ ┼ ┤>, <╰ ─ ┴ ╯>, '│', True],
      ascii   => [<+ - + +>, <+ - + +>, <+ - + +>, '|', True],
      compact => [Nil,       <├ ─ ┼ ┤>, Nil,       '│', False],
      light   => [Nil,       <─ ─ ─ ─>, Nil,       ' ', False],
      none    => [Nil,       Nil,       Nil,       ' ', False],
    );

    # The grid of @rows as text: at most $width columns wide, in colour with
    # :color.
    method render(\rows, :$width = Inf, :$color --> Str:D) {
        my @rows = rows.list;
        my @columns = self.columns(@rows);
        my $mode = MODES{self.setting('table', 'mode') // 'rounded'} // MODES<rounded>;
        my ($top, $mid, $bottom, $v, $outer) = @$mode;

        # The index column: `#`, or the rows' own `index` with index_mode auto.
        my $index-mode = self.setting('table', 'index_mode') // 'always';
        my @index;
        if $index-mode eq 'auto' && @columns.first('index').defined {
            @index = @rows.map({ self.cell-text(.<index>) });
            @columns = @columns.grep(* ne 'index');
        }
        elsif $index-mode ne 'never' {
            @index = @rows.keys.map(~*);
        }

        my @header = @columns;
        my @cells  = @rows.map(-> $row { @columns.map({ $row{$_} }).List });
        my @text   = @cells.map(*.map({ self.cell-text($_) }).List);
        my @right  = @cells.map(*.map({
            nqp::istype($_, Real) && nqp::not_i(nqp::istype($_, Duration))
              && nqp::not_i(nqp::istype($_, Instant))
        }).List);

        # Natural widths, then fit: shrink the widest column, then drop the
        # rightmost columns behind a `…` column.
        my @w = @columns.keys.map(-> $c {
            ([max] @header[$c].chars, |@text.map({ .[$c].chars })) max 1
        });
        my $iw = @index ?? ([max] '#'.chars, |@index.map(*.chars)) !! 0;
        my sub total(@widths, $more = 0) {
            my $n = @widths + (@index ?? 1 !! 0) + $more;
            return 0 unless $n;
            ([+] @widths) + ($iw if @index) + $more + 2 * $n + ($n - 1)
              + ($outer ?? 2 !! 0)
        }
        my @min = @columns.keys.map({ @w[$_] min (@header[$_].chars max 4) });
        while total(@w) > $width {
            my @wide = @w.keys.grep({ @w[$_] > @min[$_] });
            last unless @wide;
            --@w[@wide.max({ @w[$_] })];
        }
        my $cut = False;
        if total(@w) > $width {
            $cut = True;
            @w.pop while @w && total(@w, 1) > $width;
            @columns = @columns.head(+@w);
            @header  = @header.head(+@w);
        }

        my $hdr = $color ?? self.sgr(self.setting('color_config', 'header') // 'green_bold') !! Nil;
        my $idx = $color ?? self.sgr(self.setting('color_config', 'row_index') // 'green_bold') !! Nil;
        my sub paint($text, $sgr) { $sgr ?? "$sgr$text\e[0m" !! $text }
        my sub fit(Str $t, $w) { $t.chars > $w ?? $t.substr(0, $w - 1) ~ '…' !! $t }
        # Pads to $w, painting only the text.
        my sub pad(Str $t, $w, $align, $sgr = Nil) {
            my $gap = $w - $t.chars;
            my $p = paint($t, $sgr);
            $align eq 'right'  ?? ' ' x $gap ~ $p
              !! $align eq 'center' ?? ' ' x ($gap div 2) ~ $p ~ ' ' x ($gap - $gap div 2)
              !! $p ~ ' ' x $gap
        }

        my @widths = (($iw if @index), |@w, (1 if $cut));
        # A mode without a top or bottom rule has Nil there.
        my sub rule($c) {
            return Nil without $c;
            my ($l, $h, $j, $r) = @$c;
            ($outer ?? $l !! '') ~ @widths.map({ $h x ($_ + 2) }).join($j) ~ ($outer ?? $r !! '')
        }
        my sub line(@cells) {
            my $edge = $outer ?? $v !! '';
            $edge ~ @cells.map({ " $_ " }).join($v) ~ $edge
        }

        my @lines;
        @lines.push: $_ with rule($top);
        @lines.push: line((
          (pad('#', $iw, 'center', $hdr) if @index),
          |@columns.keys.map({ pad(fit(@header[$_], @w[$_]), @w[$_], 'center', $hdr) }),
          ('…' if $cut),
        ));
        @lines.push: $_ with rule($mid);
        for @rows.keys -> $r {
            @lines.push: line((
              (pad(@index[$r], $iw, 'right', $idx) if @index),
              |@columns.keys.map(-> $c {
                  pad(fit(@text[$r][$c], @w[$c]), @w[$c],
                    @right[$r][$c] ?? 'right' !! 'left',
                    $color ?? self.sgr(self.setting('color_config',
                      self.cell-type(@cells[$r][$c]))) !! Nil)
              }),
              ('…' if $cut),
            ));
        }
        @lines.push: $_ with rule($bottom);
        @lines.map(*.subst(/\h+ $/, '')).join("\n")
    }

    # The width of the terminal on /dev/tty, or Nil.
    method terminal-width() {
        with %*ENV<COLUMNS> { return .Int if .Int > 0 }
        my $tty = try '/dev/tty'.IO.open;
        return Nil unless $tty;
        my @n = (try run('stty', 'size', :in($tty), :out, :err).out.slurp(:close).words) // ();
        try $tty.close;
        @n == 2 && @n[1] > 0 ?? +@n[1] !! Nil
    }

    # Prints the grid to $*OUT: on a terminal fitted to it and in colour,
    # otherwise whole and plain.
    method show(\rows, :$width is copy, :$color is copy --> Nil) {
        my $tty = ?(try $*OUT.t);
        $color //= $tty;
        $width //= $tty ?? (self.terminal-width // 80) !! Inf;
        $*OUT.print: self.render(rows, :$width, :$color) ~ "\n";
    }

    # --- conversions --------------------------------------------------------

    my constant SIZE-UNITS = %(
      b => 1, kb => 1000, mb => 1000**2, gb => 1000**3, tb => 1000**4,
      pb => 1000**5, eb => 1000**6, kib => 1024, mib => 1024**2,
      gib => 1024**3, tib => 1024**4, pib => 1024**5, eib => 1024**6,
    );
    my constant TIME-UNITS = %(
      ns => 1, us => 1_000, 'µs' => 1_000, ms => 1_000_000,
      sec => 1_000_000_000, min => 60_000_000_000, hr => 3600_000_000_000,
      day => 86400_000_000_000, wk => 604800_000_000_000,
    );

    method to-filesize(Mu \v) {
        return v if nqp::istype(v, Rakudo::Internals::RakFilesize);
        return Rakudo::Internals::RakFilesize.new(v.Int) if nqp::istype(v, Real);
        my $s = v.Str.trim;
        return Rakudo::Internals::RakFilesize.new($s.Int) if $s ~~ /^ <[+-]>? \d+ $/;
        if $s ~~ /^ (<[+-]>? \d+ ['.' \d+]?) \h* (<[a..zA..Z]>+) $/
          and SIZE-UNITS{$1.lc} -> $mult {
            return Rakudo::Internals::RakFilesize.new(($0.Rat * $mult).round);
        }
        X::Rak::Table.new(:command('into filesize'), :reason("cannot read '$s' as a filesize")).throw
    }

    method to-duration(Mu \v) {
        return v if nqp::istype(v, Duration);
        return Duration.new(v.Int / 1_000_000_000) if nqp::istype(v, Real);
        my $s = v.Str.trim;
        return Duration.new($s.Int / 1_000_000_000) if $s ~~ /^ <[+-]>? \d+ $/;
        my $t = $s.subst(/\s+/, '', :g);
        my $neg = $t.starts-with('-');
        $t .= subst(/^ <[+-]>/, '');
        my @m = $t.match(/ (\d+ ['.' \d+]?) (<-[\d.]>+) /, :g);
        my $ok = @m && @m.map(*.chars).sum == $t.chars
          && @m.map({ TIME-UNITS{~.[1]}:exists }).all;
        my $ns = $ok ?? @m.map({ .[0].Rat * TIME-UNITS{~.[1]} }).sum !! 0;
        X::Rak::Table.new(:command('into duration'), :reason("cannot read '{v}' as a duration")).throw
          unless $ok;
        Duration.new(($neg ?? -$ns !! $ns).round / 1_000_000_000)
    }

    method to-datetime(Mu \v) {
        return v if nqp::istype(v, DateTime);
        return DateTime.new(v) if nqp::istype(v, Instant);
        return DateTime.new(v.Real) if nqp::istype(v, Real);
        my $s = v.Str.trim;
        return DateTime.new($s.Int) if $s ~~ /^ <[+-]>? \d+ $/;
        my $d = try DateTime.new($s.subst(/^ (\d**4 '-' \d\d '-' \d\d) ' '/, {"$0T"}).subst(/'z' $/, 'Z'));
        return $d if $d.defined;
        $d = try Date.new($s).DateTime;
        return $d if $d.defined;
        X::Rak::Table.new(:command('into datetime'), :reason("cannot read '$s' as a datetime")).throw
    }
}

# --- builtins -----------------------------------------------------------------

# The user and group names, from /etc/passwd and /etc/group.
my %RAK-ID-NAMES;
sub RAK-ID-NAME(Str:D $file, Int:D $id) is implementation-detail {
    %RAK-ID-NAMES{$file} //= %(
      (try $file.IO.lines.map({ my @f = .split(':'); @f[2] => @f[0] if @f > 2 })) // ()
    );
    %RAK-ID-NAMES{$file}{$id} // ~$id
}

my sub rak-mode-text(Int:D $mode) {
    my @c = <r w x>;
    (8, 7 ... 0).map({ $mode +& (1 +< $_) ?? @c[(8 - $_) % 3] !! '-' }).join
}

# `ls` takes nushell's flags (rak-plans/features/tables.md#ls); `ls -h`
# shows this, as nushell's `ls -h` does.
my constant RAK-LS-DOC = %(
  description => 'List the filenames, sizes, and modification times of items in a directory.',
  search-terms => ('dir',),
  usage => 'ls {flags} ...(pattern)',
  flags => (
    ('h', 'help',        'Display the help message for this command'),
    ('a', 'all',         'Show hidden files.'),
    ('l', 'long',        'Get all available columns for each entry (slower; columns are platform-dependent).'),
    ('s', 'short-names', 'Only print the file names, and not the path.'),
    ('f', 'full-paths',  'Display paths as absolute paths.'),
    ('d', 'du',          'Display the apparent directory size ("disk usage") in place of the directory metadata size.'),
    ('D', 'directory',   'List the specified directory itself instead of its contents.'),
    ('m', 'mime-type',   q[Show mime-type in type column instead of 'file' (based on filenames only; files' contents are not examined).]),
    ('t', 'threads',     'Accepted for nushell; rak lists in one thread.'),
  ),
  parameters => (('...pattern', 'oneof<glob, string>', 'The glob pattern to use.'),),
  io => (nothing => 'table',),
  examples => (
    'List visible files in the current directory.' => 'ls',
    'List visible files in a subdirectory.' => 'ls subdir',
    'List visible files with full path in the parent directory.' => 'ls -f ..',
    'List Rust files.' => 'ls *.rs',
    'List the names (not paths) of the entries of a subdirectory.' => 'ls -s subdir | get name',
    'List a directory itself instead of its contents.' => 'ls -D subdir',
  ),
);

# The MIME types `ls -m` gives, by extension: those nushell gives, then
# /etc/mime.types for the others.
my constant RAK-MIME-TYPES = %(
  '7z' => 'application/x-7z-compressed', bz2 => 'application/x-bzip2',
  c => 'text/plain', conf => 'text/plain', cpp => 'text/plain', css => 'text/css',
  csv => 'text/csv', gif => 'image/gif', gz => 'application/gzip', h => 'text/plain',
  htm => 'text/html', html => 'text/html', ico => 'image/x-icon', ini => 'text/plain',
  jpeg => 'image/jpeg', jpg => 'image/jpeg', js => 'text/javascript',
  json => 'application/json', log => 'text/plain', md => 'text/markdown',
  mp3 => 'audio/mpeg', mp4 => 'video/mp4', ogg => 'audio/ogg',
  pdf => 'application/pdf', pl => 'application/x-perl', pm => 'application/x-perl',
  png => 'image/png', py => 'text/plain', rs => 'text/x-rust', sh => 'application/x-sh',
  svg => 'image/svg+xml', t => 'application/x-troff', tar => 'application/x-tar',
  tgz => 'application/x-compressed', toml => 'text/x-toml',
  tsv => 'text/tab-separated-values', ttf => 'font/ttf', txt => 'text/plain',
  wasm => 'application/wasm', wav => 'audio/wav', webp => 'image/webp',
  woff => 'application/font-woff', woff2 => 'font/woff2', xml => 'text/xml',
  xz => 'application/x-xz', yaml => 'text/x-yaml', yml => 'text/x-yaml',
  zip => 'application/zip',
);
my %RAK-SYSTEM-MIME;
my sub rak-mime-type(Str:D $name --> Str:D) {
    my $base = $name.substr(($name.rindex('/') // -1) + 1);
    my $dot  = $base.rindex('.') // return 'unknown';
    return 'unknown' if $dot == 0;
    my $ext = $base.substr($dot + 1).lc;
    RAK-MIME-TYPES{$ext} // do {
        %RAK-SYSTEM-MIME ||= %(
          (try '/etc/mime.types'.IO.lines.map({
              my @w = .split(/\s+/, :skip-empty);
              |@w.skip.map(* => @w[0]) if @w > 1 && !@w[0].starts-with('#')
          })) // (), '' => ''
        );
        %RAK-SYSTEM-MIME{$ext} || 'unknown'
    }
}

# $path made absolute, with `.` and `..` resolved without reading links
my sub rak-full-path(Str:D $path --> Str:D) {
    my @parts;
    for ($path.starts-with('/') ?? $path !! "$*CWD/$path").split('/') {
        when '' | '.' { }
        when '..'     { @parts.pop }
        default       { @parts.push: $_ }
    }
    '/' ~ @parts.join('/')
}

# The size of $path and of everything under it, links not followed
my sub rak-du(Str:D $path --> Int:D) {
    my str $p = $path;
    my Int $size = nqp::lstat($p, nqp::const::STAT_FILESIZE);
    if nqp::lstat($p, nqp::const::STAT_ISDIR) == 1
      && nqp::lstat($p, nqp::const::STAT_ISLNK) == 0 {
        $size += rak-du(~$_) for (try dir($path)) // ();
    }
    $size
}

# `ls`: a table of the entries of each path, a glob in the last component
# matching names.
sub RAK-LS(*@args, *%) is implementation-detail {
    my ($all, $long, $short, $full, $du, $itself, $mime) = False xx 7;
    my sub flag(Str:D $f, Str:D $shown) {
        given $f {
            when 'h' | 'help' {
                print Rakudo::Internals::RakTable.help(RAK-LS-DOC, :color(?(try $*OUT.t)));
                return 'help'
            }
            when 'a' | 'all'         { $all    = True }
            when 'l' | 'long'        { $long   = True }
            when 's' | 'short-names' { $short  = True }
            when 'f' | 'full-paths'  { $full   = True }
            when 'd' | 'du'          { $du     = True }
            when 'D' | 'directory'   { $itself = True }
            when 'm' | 'mime-type'   { $mime   = True }
            when 't' | 'threads'     { }
            default { X::Rak::Table.new(:command<ls>, :reason("unknown option $shown")).throw }
        }
        ''
    }
    my @paths;
    for @args.map(*.Str) -> $a {
        if $a.starts-with('--') && $a.chars > 2 {
            return Nil if flag($a.substr(2), $a) eq 'help';
        }
        elsif $a.starts-with('-') && $a.chars > 1 {
            for $a.substr(1).comb {
                return Nil if flag($_, "-$_") eq 'help';
            }
        }
        else { @paths.push: $a }
    }
    @paths ||= '.';

    my sub join-path(Str $dir, Str $name) {
        $dir eq '.' ?? $name !! $dir.ends-with('/') ?? "$dir$name" !! "$dir/$name"
    }
    my sub glob-match(Str $glob, Str $name) {
        my @g = $glob.comb;
        my @s = $name.comb;
        my int $gi = 0; my int $si = 0; my int $star = -1; my int $mark = 0;
        while $si < @s {
            if $gi < @g && (@g[$gi] eq '?' || @g[$gi] eq @s[$si]) { ++$gi; ++$si }
            elsif $gi < @g && @g[$gi] eq '*' { $star = $gi; ++$gi; $mark = $si }
            elsif $star >= 0 { $gi = $star + 1; ++$mark; $si = $mark }
            else { return False }
        }
        ++$gi while $gi < @g && @g[$gi] eq '*';
        $gi == @g
    }
    my sub entries(Str $dir) {
        my $listing := try dir($dir);
        X::Rak::Table.new(:command<ls>, :reason("$dir: cannot read the directory")).throw
          without $listing;
        $listing.map(*.basename)
    }

    my @names;
    for @paths -> $p {
        if $p.contains(/<[*?]>/) {
            my $dir  = $p.contains('/') ?? $p.substr(0, $p.rindex('/') + 1) !! '.';
            my $base = $p.contains('/') ?? $p.substr($p.rindex('/') + 1) !! $p;
            my $dot  = $all || $base.starts-with('.');
            @names.append: entries($dir eq '' ?? '/' !! $dir)
              .grep({ $dot || !.starts-with('.') })
              .grep({ glob-match($base, $_) })
              .map({ $dir eq '.' && !$p.starts-with('./') ?? $_ !! "$dir$_" });
        }
        elsif !nqp::lstat(nqp::unbox_s($p), nqp::const::STAT_EXISTS) {
            # lstat's other questions die on a missing path
            X::Rak::Table.new(:command<ls>, :reason("$p: no such file or directory")).throw;
        }
        elsif !$itself
          && nqp::lstat(nqp::unbox_s($p), nqp::const::STAT_ISDIR) == 1
          && nqp::lstat(nqp::unbox_s($p), nqp::const::STAT_ISLNK) == 0 {
            @names.append: entries($p).grep({ $all || !.starts-with('.') })
              .map({ join-path($p, $_) });
        }
        else {
            @names.push: $p;
        }
    }

    my sub time(str $n, int $which) {
        my $t := try nqp::lstat_time($n, $which);
        $t.defined && $t > 0 ?? DateTime.new(Instant.from-posix($t)).local !! Nil
    }
    @names.sort.map(-> $name {
        my str $n = $name;
        my $link  = nqp::lstat($n, nqp::const::STAT_ISLNK) == 1;
        my $isdir = !$link && nqp::lstat($n, nqp::const::STAT_ISDIR) == 1;
        my %row is Hash::Ordered;
        %row<name> = $short ?? $name.subst(/ '/'+ $/, '').subst(/^ .* '/' /, '')
          !! $full ?? rak-full-path($name) !! $name;
        %row<type> = $link ?? 'symlink' !! $isdir ?? 'dir'
          !! $mime ?? rak-mime-type($name) !! 'file';
        my $mode = nqp::lstat($n, nqp::const::STAT_PLATFORM_MODE);
        if $long {
            %row<target>    = $link ?? nqp::readlink($n) !! Nil;
            %row<readonly>  = !($mode +& 0o222);
            %row<mode>      = rak-mode-text($mode);
            %row<num_links> = nqp::lstat($n, nqp::const::STAT_PLATFORM_NLINKS);
            %row<inode>     = nqp::lstat($n, nqp::const::STAT_PLATFORM_INODE);
            %row<user>      = RAK-ID-NAME('/etc/passwd', nqp::lstat($n, nqp::const::STAT_UID));
            %row<group>     = RAK-ID-NAME('/etc/group', nqp::lstat($n, nqp::const::STAT_GID));
        }
        %row<size> = Rakudo::Internals::RakFilesize.new(
          $du && $isdir ?? rak-du($name) !! nqp::lstat($n, nqp::const::STAT_FILESIZE));
        if $long {
            %row<created>  = time($n, nqp::const::STAT_CREATETIME);
            %row<accessed> = time($n, nqp::const::STAT_ACCESSTIME);
        }
        %row<modified> = time($n, nqp::const::STAT_MODIFYTIME);
        %row
    }).Array
}

# A redirected `ls`: a target with a format (`ls >files.yaml`) gets the
# table, encoded; any other redirection runs GNU ls.
sub RAK-LS-REDIRECTED($capture, *@args, *%redirs) is implementation-detail {
    my $target := %redirs<out> // %redirs<append>;
    if %redirs.elems == 1 && $target.defined
      && Rakudo::Internals::RakFormat.of(~$target) {
        RAK-REDIRECT-OUT(~$target, %redirs<append>:exists ?? 'a' !! 'w',
          { RAK-LS(|@args) })
    }
    else {
        RAK-RUN-COMMAND('ls', $capture, |@args, |%redirs)
    }
}

# The input of a topical command: what is piped into it, else the topic.
sub RAK-TOPICAL-INPUT(Mu \stdin, Mu \topic, :$reads, :$command) is raw is implementation-detail {
    my \v = nqp::eqaddr(stdin, Rakudo::Internals::RakNoStdin)
      ?? (nqp::isconcrete(topic) || !$command
           ?? topic
           !! X::Rak::Table.new(:$command,
                :reason('no input (nothing piped, and $_ is undefined)')).throw)
      !! RAK-PIPE-VALUE(stdin, :$reads);
    nqp::istype(v, Seq) ?? v.cache !! v<>
}

# `is topical` and `is reads<…>` (rak-plans/features/tables.md#topical-commands).
# The compiler adds the hidden `:topic($_)` parameter; the traits mark the
# routine so a call in command position passes the input.
my role Rakudo::Internals::RakTopical {
    method rak-topical(--> True) { }
}
my role Rakudo::Internals::RakReads {
    has $.rak-reads;
}
multi sub trait_mod:<is>(Routine:D $r, :$topical!) is implementation-detail {
    $r.^mixin(Rakudo::Internals::RakTopical) if $topical;
}
multi sub trait_mod:<is>(Routine:D $r, :$reads!) is implementation-detail {
    my @formats = $reads.list.map(*.Str);
    for @formats -> $f {
        die "is reads: unknown format $f (lines, json, jsonl, yaml or text)"
          unless $f eq any(<lines json jsonl yaml text>);
    }
    $r does Rakudo::Internals::RakReads(@formats.List);
}

# The input of a routine `is reads<…>` called as a pipeline stage.
sub RAK-PIPE-VALUE-FOR(&routine, Mu \v) is raw is implementation-detail {
    RAK-PIPE-VALUE(v, :reads(&routine.rak-reads))
}

# A topical routine called in command position: its words are allomorphs,
# as in `<…>`, and its input the piped value, else the call site's $_.
sub RAK-TOPICAL-CALL(&routine, **@args,
  Mu :$stdin is raw = Rakudo::Internals::RakNoStdin, Mu :$topic is raw, :$piped
) is raw is implementation-detail {
    my $reads := nqp::can(&routine, 'rak-reads') ?? &routine.rak-reads !! Nil;
    routine(|@args.map({ nqp::istype($_, Str) ?? val($_) !! $_ }),
      :topic(RAK-TOPICAL-INPUT($stdin, $topic, :$reads,
        :command(&routine.name.subst(/^ 'RAK-BUILTIN-' /, '')))))
}

# A table's rows, or a lone hash as one row.
my sub rak-rows(Str:D $command, Mu \v) {
    nqp::istype(v, Map) && nqp::isconcrete(v)
      ?? (v,)
      !! nqp::istype(v, Positional) || nqp::istype(v, Iterable)
        ?? v.list
        !! X::Rak::Table.new(:$command, :reason("needs a table, got {v.^name}")).throw
}

# Whether the input is a lone hash: one row, given back as one.
my sub rak-lone(Mu \v) { nqp::istype(v, Map) && nqp::isconcrete(v) }

my sub rak-copy(Map:D $row, @keys) {
    my %h is Hash::Ordered;
    %h{$_} = $row{$_} for @keys;
    %h
}

my sub rak-keys(Map:D $row) {
    nqp::istype($row, Hash::Ordered) ?? $row.keys !! $row.keys.sort
}

# The builtin topical commands (rak-plans/features/tables.md#topical-commands).
# In rak mode a command word `name` finds `&RAK-BUILTIN-name` here, unless the
# program declares a routine of that name; plain Raku never sees them. The
# setting is no rak code, so each spells out the `:topic($_)` parameter that
# `is topical` adds in rak.
sub RAK-BUILTIN-select(*@columns, :topic($_) is raw)
  is topical is reads<yaml> is implementation-detail {
    my @a = @columns.map(*.Str);
    my @rows = rak-rows('select', $_).map({ rak-copy($_, @a) });
    rak-lone($_) ?? @rows[0] !! @rows
}

sub RAK-BUILTIN-reject(*@columns, :topic($_) is raw)
  is topical is reads<yaml> is implementation-detail {
    my @a = @columns.map(*.Str);
    my @rows = rak-rows('reject', $_).map({ rak-copy($_, rak-keys($_).grep(* ∉ @a)) });
    rak-lone($_) ?? @rows[0] !! @rows
}

sub RAK-BUILTIN-drop(*@args, :topic($_) is raw) is topical is implementation-detail {
    my @a = @args.map(*.Str);
    my @rows = rak-rows('drop', $_);
    if @a && @a[0] eq 'column' {
        my $n = (@a[1] // 1).Int;
        my @columns = Rakudo::Internals::RakTable.columns(@rows);
        my @keep = @columns.head(max 0, @columns - $n);
        my @out = @rows.map(-> $row { rak-copy($row, @keep.grep({ $row{$_}:exists })) });
        rak-lone($_) ?? @out[0] !! @out
    }
    else {
        my $n = (@a[0] // 1).Int;
        @rows.head(max 0, @rows - $n).Array
    }
}

sub RAK-BUILTIN-sort-by(*@args, :topic($_) is raw)
  is topical is reads<yaml> is implementation-detail {
    my @a = @args.map(*.Str);
    my $reverse = so @a.grep('-r' | '--reverse');
    my @columns = @a.grep({ !.starts-with('-') });
    X::Rak::Table.new(:command<sort-by>, :reason('needs a column')).throw unless @columns;
    my @rows = rak-rows('sort-by', $_).sort(-> $x, $y {
        [||] @columns.map(-> $c {
            my \l = $x{$c};
            my \r = $y{$c};
            !l.defined && !r.defined ?? Same
              !! !l.defined ?? More
              !! !r.defined ?? Less
              !! l cmp r
        })
    });
    ($reverse ?? @rows.reverse !! @rows).Array
}

sub RAK-BUILTIN-get(*@args, :topic($_) is raw)
  is topical is reads<yaml> is implementation-detail {
    X::Rak::Table.new(:command<get>, :reason('needs a column')).throw unless @args;
    my $c = @args[0].Str;
    rak-lone($_) ?? $_{$c} !! rak-rows('get', $_).map({ .{$c} }).Array
}

sub RAK-BUILTIN-table(*@args, :topic($_) is raw) is topical is implementation-detail {
    my @a = @args.map(*.Str);
    my $width;
    for @a.kv -> $i, $w {
        $width = @a[$i + 1].Int if $w eq '-w' | '--width';
    }
    my @rows = rak-lone($_) ?? ($_,) !! rak-rows('table', $_);
    Rakudo::Internals::RakTableText.from-rows(@rows, $width)
}

sub RAK-BUILTIN-into(*@args, :topic($input) is raw) is topical is implementation-detail {
    my @a = @args.map(*.Str);
    my $type = @a.shift
      // X::Rak::Table.new(:command<into>, :reason('needs filesize, duration or datetime')).throw;
    my &conv = do given $type {
        when 'filesize' { -> \v { Rakudo::Internals::RakTable.to-filesize(v) } }
        when 'duration' { -> \v { Rakudo::Internals::RakTable.to-duration(v) } }
        when 'datetime' { -> \v { Rakudo::Internals::RakTable.to-datetime(v) } }
        default {
            X::Rak::Table.new(:command<into>, :reason("cannot convert into $type")).throw
        }
    };
    my &opt = -> \v { nqp::isconcrete(v) ?? conv(v) !! v };
    if @a {
        my @rows = rak-rows("into $type", $input).map(-> $row {
            my %h is Hash::Ordered;
            for rak-keys($row) -> $k {
                %h{$k} = $k ∈ @a ?? opt($row{$k}) !! $row{$k};
            }
            %h
        });
        rak-lone($input) ?? @rows[0] !! @rows
    }
    elsif nqp::istype($input, Positional) || nqp::istype($input, Iterable) && !nqp::istype($input, Str) {
        $input.list.map({ opt($_) }).Array
    }
    else {
        conv($input)
    }
}
