use Test;

# TEM (rak-plans/features/tem.md): REPL::TEM draws the transcript and the
# input on a screen of rows, which these tests compare as text, and a real
# session in TEM leaves its plain copy in the scrollback.

plan 17;

sub transcript() {
    my $t = REPL::Transcript.new;
    $t.start(:prompt('[0] > '), :source('say "hi"')); $t.output("hi\n"); $t.finish(0);
    $t.start(:prompt('[0] > '), :source('die')); $t.error('Died'); $t.finish(1);
    $t.start(:prompt('[0] > '), :source('lines'));
    $t.output((1..30).map({ "line $_\n" }).join);
    $t.finish(0);
    $t
}

sub keys($tem, *@k) { $tem.key($_) for @k }

subtest 'the input below the transcript' => {
    my $tem = REPL::TEM.new(:transcript(transcript), :rows(20), :cols(30));
    $tem.begin(:prompt('[1] > '));
    keys $tem, 'a', 'b', 'c', 'CursorLeft', 'X';
    is $tem.text, q:to/END/.chomp, 'drawn';
        [0] > say "hi"
        hi
        [0] > die
        Died
        [0] > lines
        line 1
        line 2
        line 3
        line 4
        line 5
        … 25 more lines
        [1] > abXc
        END
    is-deeply $tem.frame<cursor>, (11, 9), 'the cursor';
    is $tem.key('Ctrl-M'), 'abXc', 'Enter submits';
}

subtest 'a failed submission has a red prompt' => {
    my $tem = REPL::TEM.new(:transcript(transcript), :rows(20), :cols(30));
    $tem.begin(:prompt('[1] > '));
    my @rows = $tem.frame<rows>;
    ok @rows[2].starts-with("\e[31m[0] >"), 'the failed one';
    nok @rows[0].contains("\e[31m"), 'not the others';
    nok @rows[11].contains("\e[31m"), 'nor the next prompt';
}

subtest 'folding' => {
    my $tem = REPL::TEM.new(:transcript(transcript), :rows(40), :cols(30));
    $tem.begin(:prompt('[1] > '));
    keys $tem, 'Alt-k';
    is $tem.focus, 'transcript', 'Alt-k selects';
    is $tem.selected, 2, 'the last submission';
    keys $tem, 'Ctrl-I';
    like $tem.text, / 'line 30' \n '[1] >' /, 'Tab expands';
    keys $tem, 'o';
    like $tem.text, / '25 more lines' /, 'o folds';
    keys $tem, 'k', 'k', 'Ctrl-I';
    is $tem.selected, 0, 'k goes up';
    like $tem.text, / '25 more lines' /, 'a short output does not fold';
    keys $tem, 'Ctrl-[';
    is $tem.focus, 'input', 'Esc goes back';
    nok $tem.selected.defined, 'with no selection';
}

subtest 'keys and bindings' => {
    my $tem = REPL::TEM.new(:transcript(transcript), :rows(40), :cols(30));
    $tem.begin(:prompt('[1] > '));
    keys $tem, 'Alt-o';
    is $tem.take-page, (1..30).map({ "line $_\n" }).join, 'Alt-o pages the last output';
    keys $tem, 'Shift-PageUp';
    is $tem.selected, 2, 'Shift-PgUp selects';
    keys $tem, 'k', 'p';
    is $tem.take-page, "Died\n", 'p pages the selected one';
    keys $tem, 'Escape';

    $tem.bind: %(input => %(transcript => ['alt+u', 'shift+pgdown']),
                 transcript => %(pager => ['ctrl+g'], fold => ['enter']));
    keys $tem, 'Alt-k';
    is $tem.focus, 'input', 'a bound action loses its default keys';
    keys $tem, 'Shift-PageDown';
    is $tem.focus, 'transcript', 'tuios names: shift+pgdown';
    keys $tem, 'Escape', 'Alt-u', 'Ctrl-G';
    ok $tem.take-page, 'alt+u, ctrl+g';
    keys $tem, 'Ctrl-M';
    like $tem.text, / 'line 30' \n '[1] >' /, 'enter';
    keys $tem, 'o';
    is $tem.focus, 'input', 'an unbound key types';
    is $tem.buffer, 'o', 'into the input';

    throws-like { $tem.bind: %(input => %(paste => ['alt+v'])) }, Exception,
      message => /'no action'/, 'an unknown action';
    throws-like { $tem.bind: %(input => %(pager => ['hyper+v'])) }, Exception,
      message => /'unknown modifier'/, 'an unknown modifier';
}

subtest 'scrolling' => {
    my $tem = REPL::TEM.new(:transcript(transcript), :rows(5), :cols(30));
    $tem.begin(:prompt('[1] > '));
    is $tem.text.lines.tail, '[1] >', 'the input is at the bottom';
    keys $tem, 'PageUp';
    is $tem.text.lines[*-2], 'line 2', 'PageUp';
    is $tem.text.lines.tail, ' ↓ 4 more rows', 'the bottom row says what is below';
    keys $tem, 'PageDown';
    is $tem.text.lines.tail, '[1] >', 'PageDown';
    keys $tem, 'Alt-k', 'k', 'k';
    is $tem.text.lines.head, '[0] > say "hi"', 'the selection comes into view';
}

subtest 'editing' => {
    my @history = 'old one', 'old two';
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new), :@history,
      :complete(-> $line, $pos { (("{$line}ay", $pos + 2), ("{$line}ort", $pos + 3)) }));
    $tem.begin(:prompt('> '));
    keys $tem, 'f', 'o', 'o', "Alt-\r", 'b', 'a', 'r';
    is $tem.buffer, "foo\nbar", 'Alt-Enter adds a line';
    is $tem.text, "> foo\n  bar", 'drawn under the first';
    keys $tem, 'CursorUp', 'Ctrl-E', 'Backspace';
    is $tem.buffer, "fo\nbar", 'Up moves in the input';
    keys $tem, 'CursorUp';
    is $tem.buffer, 'old two', 'Up on the first line: history';
    keys $tem, 'CursorDown';
    is $tem.buffer, "fo\nbar", 'Down brings the input back';
    keys $tem, 'Ctrl-U', 's', 'Ctrl-I';
    is $tem.buffer, "fo\nsay", 'Tab completes';
    keys $tem, 'Ctrl-I';
    is $tem.buffer, "fo\nsort", 'Tab again: the next completion';
    keys $tem, 'Ctrl-W';
    is $tem.buffer, "fo\n", 'Ctrl-W';
    keys $tem, 'Ctrl-C';
    is $tem.buffer, '', 'Ctrl-C clears';
    is $tem.key('Ctrl-D'), False, 'Ctrl-D on an empty input ends it';
}

subtest 'continuing an incomplete submission' => {
    my $t = REPL::Transcript.new;
    $t.start(:prompt('[0] > '), :source('for 1..2 {'));
    my $tem = REPL::TEM.new(:transcript($t));
    $tem.begin(:prompt('[0] > '), :pending("for 1..2 \{\n"));
    keys $tem, |'say $_ }'.comb;
    is $tem.text, "[0] > for 1..2 \{\n      say \$_ }", 'in the input, not the transcript';
    is $tem.key('Ctrl-M'), "for 1..2 \{\nsay \$_ }", 'the whole input';
    $tem.begin(:prompt('[0] > '), :pending("for 1..2 \{\n"));
    is $tem.key('Ctrl-C'), '', 'Ctrl-C drops it';
    ok $tem.take-cancelled, 'and says so';
}

subtest 'wide characters take two columns' => {
    my $t = REPL::Transcript.new;
    $t.start(:prompt('> '), :source('k')); $t.output("日本語です\n"); $t.finish(0);
    my $tem = REPL::TEM.new(:transcript($t), :rows(6), :cols(7));
    $tem.begin(:prompt('> '));
    is $tem.frame<rows>[1], '日本語', 'a row holds as many as fit';
    is $tem.frame<rows>[2], 'です', 'the rest wraps';
    keys $tem, '日', '本';
    is-deeply $tem.frame<cursor>, (3, 6), 'the cursor counts columns';
    keys $tem, '語';
    is-deeply $tem.frame<cursor>, (4, 2), 'one that does not fit wraps whole';
    keys $tem, 'CursorLeft';
    is-deeply $tem.frame<cursor>, (4, 0), 'before a wide one that does not fit';
    keys $tem, 'e', "\x[301]";
    is $tem.buffer, "日本é語", 'a combining mark joins its letter';
    is-deeply $tem.cursor, (0, 3), 'the cursor stays after it';
    is-deeply $tem.frame<cursor>, (4, 0), 'which takes no column';
}

subtest 'the mouse, and copying' => {
    my $tem = REPL::TEM.new(:transcript(transcript), :rows(20), :cols(30));
    $tem.begin(:prompt('[1] > '));
    $tem.frame;
    $tem.click(2);
    is $tem.selected, 1, 'a click selects the submission on its row';
    is $tem.focus, 'transcript', 'and moves the focus';
    $tem.click(6);
    is $tem.selected, 2, 'any of its rows';
    $tem.frame;
    $tem.click(7);
    like $tem.text, / ^ '[0] > lines' \n 'line 1' \n .* 'line 18' \n ' ↓ 12 more rows' $ /,
      'a click on the selected one expands it, from its top';
    $tem.click(19);
    is $tem.focus, 'input', 'a click on the input goes back to it';
    $tem.wheel(-1);
    is $tem.text.lines.tail, ' ↓ 3 more rows', 'the wheel scrolls up';
    $tem.wheel(+1);
    is $tem.text.lines.tail, '[1] >', 'and down';

    keys $tem, 'Alt-y';
    is $tem.take-copy, (1..30).map({ "line $_\n" }).join, 'Alt-y copies the last output';
    nok $tem.take-copy.defined, 'once';
    keys $tem, 'Alt-k', 'k', 'y';
    is $tem.take-copy, "Died\n", 'y, the selected one, without its colors';
    ok $tem.mouse, 'the mouse is on';
    keys $tem, 'Alt-m';
    nok $tem.mouse, 'Alt-m turns it off';
}

subtest 'the feedback lines' => {
    # stages: the spaced pipes cut the input; expr: the offset of the cursor
    my &feedback = -> $buffer, $pos {
        my @stages;
        my $from = 0;
        for $buffer.split(/ \h '|' \h /, :v) -> $piece, $pipe? {
            @stages.push: Map.new: (:from(+$from), :to($from + $piece.chars),
              :syntax($piece.starts-with('ls') ?? 'shell' !! 'plain'),
              :in(@stages ?? 'values' !! ''), :out($piece.starts-with('ls') ?? 'table' !! '?'));
            $from += $piece.chars + ($pipe // '').chars;
        }
        Map.new: (:@stages, :expr("at $pos"))
    }
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new), :&feedback, :!color,
      :rows(12), :cols(30));
    $tem.begin(:prompt('[1] > '));
    keys $tem, |'ls -l | grep foo'.comb;
    is $tem.text, q:to/END/.chomp, 'a field under each stage, then the expr line';
        [1] > ls -l | grep foo
              table‾ values ?_
        at 16
        END
    keys $tem, 'Ctrl-A';
    is $tem.text.lines.tail, 'at 0', 'the expr line follows the cursor';
    keys $tem, 'Ctrl-E', "Alt-\r", '|', ' ', 's', 'o', 'r', 't';
    is $tem.text.lines[1..2].join("\n"), "      | sort\n      _v ?__",
      'a stage over two lines: its part on the cursor line';
    keys $tem, 'Alt-f';
    is $tem.text.lines.elems, 2, 'Alt-f hides them';
    keys $tem, 'Alt-f';
    $tem.rows = 11;
    is $tem.text.lines.elems, 2, 'so does a short screen';
    my $narrow = REPL::TEM.new(:transcript(REPL::Transcript.new), :&feedback, :!color,
      :rows(12), :cols(30));
    $narrow.begin(:prompt('> '));
    keys $narrow, |'ls | xy | z'.comb;
    is $narrow.text.lines[1], '  ‾t‾ v ?_ __',
      'narrow fields shrink to initials, then to the bar';
}

subtest 'the cursor path on the expr line' => {
    my @path = |<comp-unit statementlist statement EXPR>.map({ Map.new: (:name($_), :class(Nil)) }),
      Map.new((:name<variable>, :class<variable>)), Map.new((:name<sigil>, :class<variable>));
    my $rooted = True;
    my &feedback = -> $buffer, $pos {
        Map.new: (:stages(()), :expr('variable $a'), :path(@path.List), :$rooted)
    }
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new), :&feedback, :!color,
      :rows(12), :cols(80));
    $tem.begin(:prompt('> '));
    keys $tem, '$', 'a';
    is $tem.text.lines.tail, 'comp-unit › statementlist › statement › EXPR › variable › sigil   variable $a',
      'from the root, then the expr';
    $tem.cols = 41;
    is $tem.text.lines.tail, '… › EXPR › variable › sigil   variable $a',
      'too long: the outer rules give way';
    $tem.cols = 40;
    is $tem.text.lines.tail, '… › variable › sigil   variable $a', 'one column less, one rule less';
    $tem.cols = 20;
    is $tem.text.lines.tail, '… › sigil   variabl…', 'the innermost rule stays';
    $tem.cols = 81;
    $rooted = False;
    keys $tem, ' ';
    is $tem.text.lines.tail, '… › comp-unit › statementlist › statement › EXPR › variable › sigil   variable $a',
      'not from the root: … first';
    $rooted = True;
    my $color = REPL::TEM.new(:transcript(REPL::Transcript.new), :&feedback, :color,
      :sgr(Map.new((:variable("\e[3;96m")))), :rows(12), :cols(80));
    $color.begin(:prompt('> '));
    keys $color, '$';
    like $color.frame<rows>.join, / "\e[2mEXPR\e[0m" .* "\e[3;96mvariable\e[0m" /,
      'in color: a rule in the color of its class, the others dim';
}

subtest 'the input in the colors of its classes' => {
    # the feedback colors the input: `say` a routine, numbers on each line
    my &feedback = -> $buffer, $pos {
        my @spans = $buffer.match(/ 'say' | \d+ /, :g).map({
            Map.new: (:from(.from), :to(.to), :class(.Str eq 'say' ?? 'routine' !! 'number'))
        });
        Map.new: (:stages(()), :expr(''), :@spans)
    }
    my %sgr = routine => "\e[34m", number => "\e[31m";
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new), :&feedback, :color, :%sgr,
      :rows(12), :cols(80));
    $tem.begin(:prompt('> '));
    keys $tem, |'say 1,'.comb, "Alt-\r", '2';
    my @rows = $tem.frame<rows>;
    is @rows[0], "> \e[34msay\e[0m \e[31m1\e[0m,", 'each span in its color';
    is @rows[1], "  \e[31m2\e[0m", 'on every line of the input';
    is $tem.text.lines[0], '> say 1,', 'the text is the same';
    $tem.key('Ctrl-M');
    $tem.transcript.start(:prompt('> '), :source("say 1,\n2"));
    is $tem.frame<rows>[0], "> \e[34msay\e[0m \e[31m1\e[0m,", 'a submission keeps its colors';
    my $plain = REPL::TEM.new(:transcript(REPL::Transcript.new), :&feedback, :!color, :%sgr,
      :rows(12), :cols(80));
    $plain.begin(:prompt('> '));
    keys $plain, |'say 1'.comb;
    is $plain.frame<rows>[0], '> say 1', 'none without color';
    nok $tem.plain.contains("\e[34m"), 'nor in the copy left in the scrollback';
}

subtest 'the status line' => {
    my %status = :cwd($*HOME.add('git/rak').absolute), :branch<irak-tem>;
    my $tem = REPL::TEM.new(:transcript(transcript), :status({ %status.Map }), :!color,
      :rows(8), :cols(50));
    $tem.begin(:prompt('[1] > '));
    my @lines = $tem.text.lines;
    is @lines.elems, 8, 'it takes the bottom row';
    is @lines.tail, '~/git/rak  irak-tem                   [1] · exit 0',
      'the directory, the branch, the number, the last status';
    is @lines[*-2], '[1] >', 'the input above it';
    $tem.click(7);
    is $tem.focus, 'input', 'a click on it selects nothing';
    keys $tem, 'Alt-m', 'Alt-f';
    is $tem.text.lines.tail, '~/git/rak  [1] · mouse off · feedback off · exit 0',
      'the modes that are not the default, before the branch';
    $tem.cols = 30;
    is $tem.text.lines.tail, '~/git/rak         [1] · exit 0', 'too narrow: the modes go too';
    $tem.cols = 12;
    is $tem.text.lines.tail, '…rak  exit 0', 'then the number, then the directory is cut';

    my $t = REPL::Transcript.new;
    $t.start(:prompt('[0] > '), :source('die')); $t.error('Died'); $t.finish(1);
    my $color = REPL::TEM.new(:transcript($t), :status({ %status.Map }), :rows(8), :cols(50));
    $color.begin(:prompt('[0] > '));
    like $color.frame<rows>.tail, / "\e[22;31mexit 1" /, 'a failure in red, not dimmed';
    like $color.frame<rows>.tail, / " ─" "─"+ " " /, 'a rule across the gap';
    $t.start(:prompt('[0] > '), :source('sleep 9'));
    my $running = REPL::TEM.new(:transcript($t), :status({ %status.Map }), :!color,
      :rows(8), :cols(50));
    like $running.text.lines.tail, / '[0] · running 0s' $ /, 'how long the running one has run';
    %status<interrupts> = 1;
    like $running.text.lines.tail, / '[0] · stopping' $ /, 'after ^C, stopping';
    %status<interrupts> = 2;
    like $running.text.lines.tail, / '^C again to quit irak' $ /, 'then a warning';
    %status<interrupts>:delete;
}

subtest 'the counts line of a running submission' => {
    sub stage($from, $to, $syntax, $in, $out) {
        Map.new: 'from', $from, 'to', $to, 'syntax', $syntax, 'in', $in, 'out', $out
    }
    sub count($count, $running, $unknown) {
        Map.new: 'count', $count, 'running', $running, 'unknown', $unknown
    }
    # `- ` is the topic prefix: the compiled code, whose offsets key the
    # counts, starts after it
    my @stages = stage(2, 6, 'shell', '', 'bytes'), stage(9, 13, 'shell', 'bytes', 'bytes'),
      stage(16, 25, 'plain', 'lines', '?'), stage(28, 35, 'plain', 'values', '?');
    @stages = @stages.map({ Map.new: (|$_, 'key', .<from> - 2) });
    my %counts = '0' => count(0, False, True), '7' => count(48211, True, False),
      '14' => count(12, True, False);
    my %status = cwd => '/', stages => @stages.List, counts => %counts.Map;
    my $t = REPL::Transcript.new;
    $t.start(:prompt('[0] > '), :source('- ls x | ^cat | ->grep(/a/) | ->elems'));
    $t.output("out\n");
    my $tem = REPL::TEM.new(:transcript($t), :status({ %status.Map }), :!color,
      :rows(12), :cols(60));
    my @lines = $tem.text.lines;
    my $at = @lines.first(*.starts-with('[0] >'), :k);
    is @lines[$at + 1], '        bytes ‾b b‾‾ _lines → ?_ values ?',
      'under the running submission, its stages line';
    is @lines[$at + 2], '        ‾‾?‾‾ 48211═ ════12═════ ________',
      'then the counts line: ? for a pipe, ═ while running, empty not started';
    is @lines[$at + 3], 'out', 'then the output';
    %counts<7> = count(1234567, True, False);
    %status<counts> = %counts.Map;
    like $tem.text.lines[$at + 2], / '═1M═' /, 'a count that does not fit is shortened';
    like @lines.tail, / '[0] · running 0s' $ /,
      'the status line stays alone at the bottom';
    my $color = REPL::TEM.new(:transcript($t), :status({ %status.Map }),
      :rows(12), :cols(60));
    like $color.frame<rows>[$at + 2], / "\e[33m──" /, 'running in yellow';
    $tem.rows = 11;
    unlike $tem.text, / '══' /, 'not on a screen of fewer than 12 rows';
    $tem.rows = 12;
    %status<stages> = %status<stages>.head(1).List;
    unlike $tem.text, / '?' /, 'nor for a single stage';
    $t.finish(0);
    $tem.begin(:prompt('[1] > '));
    unlike $tem.text, / '1M' /, 'nor once the submission ended';
}

subtest 'a session in TEM' => {
    my $rak = $*PROGRAM.absolute.IO.parent(4).add('rak');
    my $json = $*TMPDIR.add("irak-tem-{$*PID}.json");
    LEAVE try $json.unlink;
    my $keys = 'sleep 4; printf \'say "hi"\r\'; sleep 1; printf \'1 + 2\r\'; sleep 1; '
      ~ 'printf \'for 1..2 {\r\'; sleep 1; printf \'say $_ }\r\'; sleep 1.5; '
      ~ 'printf \'\004\'; sleep 1';
    my $p = run 'sh', '-c', "($keys) | timeout 60 script -qec '$rak' /dev/null", :out, :err,
      :env(%*ENV, IRAK_TEM => 1, RAK_PAGER => '',
                  RAKUDO_IRAK_TRANSCRIPT => ~$json);
    my $screen = $p.out.slurp(:close);
    $p.err.slurp(:close);
    ok $screen.contains("\e[?1049h"), 'TEM takes the alternate screen';
    my $copy = $screen.split("\e[?1049l").tail
      .subst(/ \e '[' <[0..9;?]>* <[a..zA..Z]> /, '', :g).subst("\r", '', :g);
    is $copy, q:to/END/, 'and leaves its copy in the scrollback';
        [0] > say "hi"
        hi
        [0] > 1 + 2
        3
        [1] > for 1..2 {
              say $_ }
        1
        2
        END
    my @entries = Rakudo::Internals::JSON.from-json($json.slurp);
    is @entries.elems, 3, 'three submissions';
    is @entries[2]<source>, "for 1..2 \{\nsay \$_ }", 'the continued one whole';
}

subtest '`tem` turns TEM on and off' => {
    my $rak = $*PROGRAM.absolute.IO.parent(4).add('rak');
    my $json = $*TMPDIR.add("irak-tem-on-{$*PID}.json");
    LEAVE try $json.unlink;
    # outside TEM, a first Enter shows the feedback and a second one submits
    my $keys = 'sleep 4; ' ~ ("say 'before'" => 2, 'tem' => 2, "say 'inside'" => 1,
                              'tem' => 1, "say 'after'" => 2)
      .map({ "printf '\%s" ~ '\\r' x .value ~ "' \"{.key}\"; sleep 2; " }).join
      ~ "printf '\\004'; sleep 1";
    my %env = %*ENV, RAK_PAGER => '', RAKUDO_IRAK_TRANSCRIPT => ~$json;
    %env<IRAK_TEM>:delete;
    my $p = run 'sh', '-c', "($keys) | timeout 60 script -qec '$rak' /dev/null", :out, :err, :%env;
    my $screen = $p.out.slurp(:close);
    $p.err.slurp(:close);
    my @parts = $screen.split(/ "\e[?1049" <[hl]> /);
    is @parts.elems, 3, 'TEM took the alternate screen once, and left it';
    my sub plain($s) { $s.subst(/ \e '[' <[0..9;?]>* <[a..zA..Z\x20]> /, '', :g).subst("\r", '', :g) }
    like plain(@parts[0]), / 'before' .* 'irak: TEM on' /, 'turned on';
    my $copy = plain @parts[2];
    like $copy, / ^ .*? "say 'inside'" \n 'inside' \n .* 'irak: TEM off' .* 'after' /,
      'its submissions go into the scrollback when it stops';
    nok $copy.contains('before'), 'not those that were already there';
    my @entries = Rakudo::Internals::JSON.from-json($json.slurp);
    is @entries.map(*<output>).join, "before\nirak: TEM on\ninside\nirak: TEM off\nafter\n",
      'the transcript has the whole session';
}

subtest 'the irak config file' => {
    my $rak = $*PROGRAM.absolute.IO.parent(4).add('rak');
    my $config = $*TMPDIR.add("irak-tem-config-{$*PID}");
    $config.add('rak').mkdir;
    LEAVE { try .unlink for $config.add('rak').dir; try $config.add('rak').rmdir; try $config.rmdir }
    my sub session(Str:D $toml) {
        $config.add('rak/irak.toml').spurt: $toml;
        my $keys = 'sleep 4; printf \'say $_ for 1..6\r\'; sleep 2; printf \'\004\'; sleep 1';
        my $p = run 'sh', '-c', "($keys) | timeout 60 script -qec '$rak' /dev/null",
          :out, :err, :env(%*ENV, IRAK_TEM => 1, RAK_PAGER => '', XDG_CONFIG_HOME => ~$config);
        my $screen = $p.out.slurp(:close);
        $p.err.slurp(:close);
        $screen
    }
    my sub plain($s) { $s.subst(/ \e '[' <[0..9;?]>* <[a..zA..Z]> /, '', :g).subst("\r", '', :g) }
    # what TEM leaves in the scrollback, after its screen
    my sub left(Str:D $toml) { plain session($toml).split("\e[?1049l").tail }
    is left("fold = 3\nleave = 'folded'\n"), q:to/END/, 'leave folded, fold 3';
        [0] > say $_ for 1..6
        1
        2
        3
        … 3 more lines
        END
    is left("leave = 'none'\n"), '', 'leave none';
    like plain(session("fold = -1\nleave = 'all'\ncount-pipes = 1\nbogus = true\n")),
      / 'fold must be' .* 'leave must be' .* 'count-pipes must be true or false' .*
        'unknown setting bogus' .* '[0] > say $_ for 1..6' \n 1 \n /,
      'wrong settings are noted, and left out';
}
