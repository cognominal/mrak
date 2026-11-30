use Test;

# History examples and the command palette key
# (rak-plans/features/irak-history.md#history-examples,
# rak-plans/features/palette.md), on REPL::TEM's model: no terminal.

plan 6;

sub keys($tem, *@k) { $tem.key($_) for @k }

subtest 'the shipped examples' => {
    my @langs = REPL::HistoryExamples.languages.map(*.key);
    is-deeply @langs, [<en fr ru>], 'English, French, Russian';
    my @en = REPL::HistoryExamples.of('en');
    is @en.elems, 10, 'ten examples';
    ok @en.all.contains('   # '), 'each has a trailing # comment';
    for @langs.grep(* ne 'en') -> $l {
        is-deeply REPL::HistoryExamples.of($l).map(*.split('   # ')[0]).List,
          @en.map(*.split('   # ')[0]).List, "$l: the same code";
    }
    is-deeply REPL::HistoryExamples.of('xx'), @en.List, 'unknown language: English';
}

subtest 'adding, replacing, dropping' => {
    my @history = 'old';
    my $ex = REPL::HistoryExamples.new(:@history);
    $ex.add(<a b c>);
    is-deeply @history, [<old c b a>], 'pushed in reverse';
    is $ex.ordinal(3), 0, 'the last entry is the first example';
    nok $ex.ordinal(0).defined, 'an old entry is not one';
    @history.push: 'new';
    $ex.add(<x y>);
    is-deeply @history, [<old new y x>], 'adding again replaces them';
    $ex.drop;
    is-deeply @history, [<old new>], 'dropped before saving';
    nok $ex.added, 'none left';
}

subtest 'Up shows the first example first' => {
    my @history = 'old';
    my $ex  = REPL::HistoryExamples.new(:@history);
    $ex.add(<one two three>);
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new), :@history, :examples($ex));
    $tem.begin(:prompt('[0] > '));
    keys $tem, 'CursorUp';
    is $tem.buffer, 'one', 'first Up';
    keys $tem, 'CursorUp';
    is $tem.buffer, 'two', 'second Up';
}

subtest 'the tour' => {
    my @history;
    my $ex  = REPL::HistoryExamples.new(:@history);
    $ex.add(<one two three>);
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new), :@history, :examples($ex));
    $tem.begin(:prompt('[0] > '));
    keys $tem, 'CursorUp';
    is $tem.key('Ctrl-M'), 'one', 'runs the first';
    $tem.add-history('one');
    is-deeply @history, [<three two one one>], 'run unchanged, it is still added';
    $tem.begin(:prompt('[1] > '));
    is $tem.buffer, 'two', 'the next one is in the input';
    keys $tem, '!';
    is $tem.key('Ctrl-M'), 'two!', 'edited';
    $tem.begin(:prompt('[2] > '));
    is $tem.buffer, 'three', 'the tour goes on';
    $tem.key('Ctrl-M');
    $tem.begin(:prompt('[3] > '));
    is $tem.buffer, '', 'and ends after the last';
    keys $tem, 'CursorUp';
    is $tem.buffer, 'one', 'an ordinary entry';
    $tem.key('Ctrl-M');
    $tem.begin(:prompt('[4] > '));
    is $tem.buffer, '', 'does not start a tour';
}

subtest 'Ctrl-C ends the tour' => {
    my @history;
    my $ex  = REPL::HistoryExamples.new(:@history);
    $ex.add(<one two>);
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new), :@history, :examples($ex));
    $tem.begin(:prompt('[0] > '));
    keys $tem, 'CursorUp', 'Ctrl-C';
    $tem.key('Ctrl-M');
    $tem.begin(:prompt('[0] > '));
    is $tem.buffer, '', 'no next example';
}

subtest 'Alt-x and F1 ask for the palette' => {
    my $tem = REPL::TEM.new(:transcript(REPL::Transcript.new));
    $tem.begin(:prompt('[0] > '));
    nok $tem.take-palette, 'not yet';
    keys $tem, 'Alt-x';
    ok $tem.take-palette, 'Alt-x';
    nok $tem.take-palette, 'once';
    keys $tem, 'F1';
    ok $tem.take-palette, 'F1';
    $tem.bind({ input => { palette => ['ctrl+o'] } });
    keys $tem, 'Ctrl-O';
    ok $tem.take-palette, 'rebound';
}
