use Test;
use nqp;

# Help from the command palette (rak-plans/features/help.md): the cursor
# path, the suggested help entry, and Alt-h. No terminal.

plan 9;

%*ENV<RAKUDO_LINE_EDITOR> = 'none';   # keep the history file alone
my $repl = REPL.new(nqp::getcomp('Raku'), {}, True);
sub path($text, $pos) { $repl.irak-cursor-path($text, $pos) }

subtest 'the cursor path' => {
    my @p = path('my $a; $a = 1', 7);
    is @p.head, 'sigil', 'on $: the sigil first';
    ok @p.first('variable', :k) < @p.first('EXPR', :k), 'then the variable, then the assignment';
    is path('$a = 1', 0).head, 'sigil', 'an undeclared variable too';
    is path('my $a; $a = 1', 8).head, 'identifier', 'on the name: not the sigil';
    ok path('ls | grep foo', 7).grep('rak-pipeline'), 'in a pipe stage';
    is path('my ~who = "x"', 3).head, 'sigil', 'a rak sigil';
    is path('say 1', 5).head, path('say 1', 4).head, 'at the end: the token before';
    nok path('# x', 0).grep('variable' | 'sigil'), 'a comment is no variable';
    is-deeply path('BEGIN $x', 6), <sigil variable>, 'code that would run: the variable rule';
    is-deeply path('BEGIN $x | (', 9), ('rak-pipe-sep',), 'code that would run: the pipe rule';
    is-deeply path('  ', 1), (), 'nothing';
}

# The input does not parse: the tentative parse, the rules open at the
# error (docs/adr/0013-the-tentative-parse.md).
subtest 'the cursor path of a tentative parse' => {
    is-deeply path('$a = (', 0), <sigil variable EXPR statement statementlist comp-unit>,
      'a finished term of the open assignment';
    my @op = path('my $a; $a = (', 10);
    ok @op.first('infixish', :k) < @op.first('EXPR', :k), 'its operator';
    is-deeply path('say ~who (', 6).head(5), <identifier name longname desigilname variable>,
      'inside a rak-sigiled name';
    nok path(q{say '$a' ~ (}, 5).grep('variable'), 'in quotes: no variable';
    ok path(q{say '$a' ~ (}, 5).grep('quote'), 'but a quote';
    is-deeply path('ls | (', 3), <rak-pipeline statement statementlist comp-unit>,
      'on the pipe: the open pipeline';
    my @nested = path('for 1..3 { say $_ + (', 16);
    is @nested.head, 'identifier', 'in a block: the variable';
    ok @nested.first('blockoid', :k) < @nested.first('statement-control:sym<for>', :k),
      'inside the open block of the open for';
    is path('my $a; $a = 1 +* 2 ; say 3', 7).head, 'sigil', 'before an error in the middle';
    nok path('my $a; $a = 1 +* 2 ; say 3', 24).grep('statement'), 'nothing past it';
}

subtest 'the help sections' => {
    is-deeply REPL::Help.sections.map(*<name>).List,
      <pipes sigils pairs hotkeys subscripts literals shell nushell>, 'the sections';
    like REPL::Help.text('sigils', 'en'), /^ 'Sigils' /, 'the sigils text';
    is REPL::Help.text('sigils', 'fr'), REPL::Help.text('sigils', 'en'), 'English when untranslated';
    nok REPL::Help.text('nope', 'en').defined, 'an unknown section';
}

subtest 'the suggested entry' => {
    is REPL::Help.suggest(path('my $a; $a = 1', 7)), 1, 'on a sigil: sigils';
    is REPL::Help.suggest(path('ls | grep foo', 7)), 0, 'in a pipe: pipes';
    is REPL::Help.suggest(path('@a | sort', 0)), 1, 'the innermost wins: sigils';
    is REPL::Help.suggest(path('ls | (', 3)), 0, 'on a pipe that does not parse: pipes';
    is REPL::Help.suggest(path('$a = (', 0)), 1, 'on a sigil that does not parse: sigils';
    nok REPL::Help.suggest(path('say 1', 0)).defined, 'none';
}

subtest 'the suggested entry of the language cards' => {
    sub suggested($text, $pos) {
        REPL::Help.sections[REPL::Help.suggest(path($text, $pos)) // 0]<name>
    }
    is suggested('say :a(1)', 4), 'pairs', 'a colonpair';
    is suggested('say a => 1', 4), 'pairs', 'the key of a fatarrow';
    is suggested('my %h; say %h.a:exists', 16), 'pairs', 'an adverb';
    is suggested('my @a; say @a[1]', 13), 'subscripts', 'a subscript';
    is suggested('my %h; say %h<a>', 13), 'subscripts', 'a hash subscript';
    is suggested('my %h; say %h.a', 14), 'subscripts', 'a dotty subscript';
    is suggested('my @a; say @a.1', 14), 'subscripts', 'a dotty index';
    is suggested('say 42', 4), 'literals', 'a number';
    is suggested('say "x"', 5), 'literals', 'a string';
    is suggested('say [1, 2]', 4), 'literals', 'an array';
    is suggested('ls -l', 3), 'shell', 'a command argument';
    is suggested('say 1 >f', 7), 'shell', 'a redirection';
    is suggested('alias ll=ls -l', 0), 'shell', 'an alias';
    like REPL::Help.text('nushell', 'en'), /^ 'nushell builtins' .* 'sort-by' /, 'the nushell text';
    for <pairs subscripts literals shell nushell> -> $name {
        ok REPL::Help.text($name, 'en').lines.map(*.chars).max <= 80, "$name fits 80 columns";
    }
}

subtest 'the hotkeys card' => {
    my $default = REPL::Help.text('hotkeys', 'en');
    like $default, /^ 'Hotkeys' /, 'its title';
    like $default, /'Alt-x F1' \s+ 'open the command palette' \n/, 'a default binding';
    nok $default.contains('(default'), 'no default shown when nothing changed';
    like $default, /'Alt-Enter' \s+ 'add a line'/, 'the fixed keys of the input';
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new));
    $tem.bind({ input => { palette => ['ctrl+p'] }, transcript => { pager => ['v'] } });
    my $mine = REPL::Help.text('hotkeys', 'en', :keys($tem.keys));
    like $mine, /'Ctrl-P' \s+ 'open the command palette (default Alt-x F1)'/,
      'a changed input key, with its default';
    like $mine, /'v' \s+ 'open the output in the pager (default p)'/,
      'a changed transcript key';
    like $mine, /'Alt-k Shift-PageUp' \s+ 'select the last submission' \n/,
      'an unchanged key, without default';
    ok $mine.lines.map(*.chars).max <= 80, 'fits 80 columns';
}

subtest 'Alt-h asks for the help palette' => {
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new));
    $tem.begin(:prompt('[0] > '));
    $tem.key('Alt-h');
    is $tem.take-palette, 'help', 'Alt-h';
    $tem.key('Alt-x');
    is $tem.take-palette, 'all', 'Alt-x';
    $tem.key($_) for <a b>;
    is $tem.offset, 2, 'the cursor offset';
}

subtest 'the cards highlight their code as the input field does' => {
    my %sgr = $repl.irak-sgr;
    my $card = $repl.irak-help-paint(REPL::Help.text('pipes', 'en'), :%sgr);
    ok $card.contains(%sgr<command> ~ '^sort' ~ "\e[0m"), 'an external command';
    ok $card.contains(%sgr<builtin> ~ 'sort-by' ~ "\e[0m"), 'a builtin';
    ok $card.contains('commands: a Unix pipe'), 'a cell of prose stays plain';
    ok $card.contains("\n  name args "), 'a placeholder stays plain';
    my $sigils = $repl.irak-help-paint(REPL::Help.text('sigils', 'en'), :%sgr);
    ok $sigils.contains("\n  #   "), 'a lone sigil stays plain';
    ok $sigils.contains('an attribute, with its accessor'), 'prose with a keyword stays plain';
    is $card.subst(/ \e '[' <[0..9;]>* 'm' /, '', :g), REPL::Help.text('pipes', 'en'),
      'only colors are added';
    temp %*ENV<NO_COLOR> = 1;
    is $repl.irak-help-paint('  git log'), '  git log', 'NO_COLOR';
}

subtest 'the nushell card claims its commands' => {
    sub suggested($text, $pos) {
        REPL::Help.sections[$repl.irak-help-suggest($text, $pos) // 0]<name>
    }
    is suggested('ls -l', 0), 'nushell', 'ls';
    is suggested('ls -l', 3), 'nushell', 'an argument of ls';
    is suggested('ls | sort-by size', 7), 'nushell', 'a topical builtin in a stage';
    is suggested('ls | sort-by size', 14), 'nushell', 'its argument';
    is suggested('cd /tmp', 0), 'shell', 'cd is shell';
    is suggested('git log', 0), 'shell', 'an external command';
    is suggested('ls $x', 3), 'sigils', 'a variable in it is still sigils';
    is suggested('ls | sort-by size', 3), 'pipes', 'the pipe is still pipes';
    # every topical builtin defined in the setting, and nothing else
    my @builtins = 'src/core.c/Rakudo/Internals/RakTable.rakumod'.IO.slurp
      .comb(/ 'sub RAK-BUILTIN-' <( <[\w-]>+ /);
    my @claimed = REPL::Help.sections.first(*<name> eq 'nushell')<commands>.list;
    is-deeply @claimed.sort.List, ('ls', |@builtins).sort.List, 'it claims ls and every topical builtin';
    ok @claimed.grep(* ne 'ls').map({ CORE::{"&RAK-BUILTIN-$_"}:exists }).all.so,
      'each is in the setting';
}
