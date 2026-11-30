use Test;

# The irak transcript (rak-plans/features/tem.md): irak records each
# submission's prompt, source, output, value, error and status, with no
# visible change. First REPL::Transcript alone, then a session under
# script(1) that dumps its transcript through RAKUDO_IRAK_TRANSCRIPT.

plan 6;

subtest 'a submission' => {
    plan 9;
    my $t = REPL::Transcript.new;
    my @events;
    $t.events.tap: { @events.push: .<event> };
    $t.start(:prompt('[0] > '), :source('for 1..2 {'));
    $t.continue('say $_ }');
    $t.output("1\n".encode);
    $t.output('2');
    $t.output("\n");
    $t.finish(0);
    my $e = $t[0];
    is $e.prompt, '[0] > ', 'its prompt';
    is $e.source, "for 1..2 \{\nsay \$_ }", 'its lines, joined';
    is $e.output, "1\n2\n", 'its output, from bytes and text';
    is $e.status, 0, 'its status';
    nok $e.failed, 'it did not fail';
    is-deeply @events, [<started source output output output finished>],
      'an event for each change';
    $t.output("lost\n");
    is $t[0].output, "1\n2\n", 'nothing is recorded between submissions';
    $t.start(:source('die'));
    $t.quiet: { $t.output("shown\n") };
    $t.error('boom');
    $t.finish(1);
    is $t[1].output, '', 'what is printed quietly is not recorded';
    ok $t[1].failed && $t[1].error eq 'boom', 'a failed one keeps its error';
}

subtest 'bytes split inside a character' => {
    plan 1;
    my $t = REPL::Transcript.new;
    $t.start;
    my $b = "é\n".encode;
    $t.output($b.subbuf(0, 1));
    $t.output($b.subbuf(1));
    $t.finish;
    is $t[0].output, "é\n", 'the character is whole';
}

subtest 'the first and last lines of a long output' => {
    plan 3;
    my $t = REPL::Transcript.new(:keep(2));
    $t.start;
    $t.output("$_\n") for 1..7;
    $t.finish;
    is $t[0].dropped, 3, 'the lines between are counted';
    is $t[0].output, "1\n2\n… 3 lines dropped …\n6\n7\n", 'and marked';
    is $t[0].Hash<dropped>, 3, 'in its JSON too';
}

subtest 'the budget drops the oldest outputs' => {
    plan 4;
    my $t = REPL::Transcript.new(:budget(10));
    for ^3 -> $i {
        $t.start(:source("s$i"));
        $t.output("$i" x 4 ~ "\n");
        $t.finish;
    }
    ok $t[0].cleared, 'the oldest output is dropped';
    is $t[0].source, 's0', 'its submission stays';
    nok $t[1].cleared, 'the newer ones stay';
    is $t[2].output, "2222\n", 'with their output';
}

subtest 'values and JSON' => {
    plan 3;
    my $t = REPL::Transcript.new;
    $t.start(:source('{ a => [1, 2] }'));
    $t.value({ a => [1, 2] }, :format<Hash>);
    $t.finish;
    my $json = Rakudo::Internals::JSON.from-json($t.to-json);
    is-deeply $json[0]<value>, { a => [1, 2] }, 'a value serialises as itself';
    is $json[0]<format>, 'Hash', 'with its format';
    is $json[0]<status>, 0, 'and the status';
}

my $script = run(<sh -c>, 'command -v script', :out, :err).out.slurp(:close).trim;
if !$script {
    skip 'script(1) is needed to give the REPL a tty';
    exit;
}

subtest 'an irak session' => {
    plan 11;
    my $file = $*TMPDIR.add("irak-transcript-$*PID.json");
    my %env = %*ENV;
    %env<RAKUDO_RAK_FRONTEND>    = 1;
    %env<RAKU_RAK_MODE>          = 1;
    %env<RAKUDO_LINE_EDITOR>     = 'none';
    %env<RAK_PAGER>              = '';
    %env<RAKUDO_IRAK_TRANSCRIPT> = ~$file;
    my @lines = 'say "hi"', '1 + 2', '', 'die "boom"', 'for 1..2 {', 'say $_ }';
    my $proc = run $script, '-qec', "'{$*EXECUTABLE.absolute}'", '/dev/null',
      :in, :out, :err, :%env;
    $proc.in.spurt: @lines.join("\n") ~ "\n", :close;
    my $out = $proc.out.slurp(:close).subst("\r", '', :g);
    $proc.err.slurp(:close);
    my @t = $file.e ?? Rakudo::Internals::JSON.from-json($file.slurp).list !! ();
    $file.unlink;

    like $out, /'[0] > hi' \n '[0] > 3' \n .* 'boom' \n '[1] > * 1' \n '2' \n/,
      'the screen is as before';
    is @t.elems, 4, 'a blank line is no submission';
    is @t[0]<prompt>, '[0] > ', 'the prompt';
    is @t[0]<source>, 'say "hi"', 'the source';
    is @t[0]<output>, "hi\n", 'what it printed';
    is @t[1]<value>, 3, 'a value shown is kept as a value';
    is @t[1]<output>, '', 'not as output';
    is @t[2]<status>, 1, 'a failure has status 1';
    like @t[2]<error>, /boom/, 'and its error';
    is @t[3]<source>, "for 1..2 \{\nsay \$_ }", 'a multi-line source';
    is @t[3]<output>, "1\n2\n", 'and its output';
}
