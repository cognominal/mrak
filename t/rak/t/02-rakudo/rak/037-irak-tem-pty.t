use Test;

# TEM runs external commands on rak-pty (src/rak-pty/rak-pty.c): a command
# still sees a terminal, its output goes into the transcript instead of over
# TEM's screen, ^C reaches it, a full-screen program gets the terminal, and
# the keys it did not read go to the next prompt.
# See rak-plans/features/tem.md, step 3.

my $root = $*PROGRAM.absolute.IO.parent(4);
my $pty  = $root.add('rak-pty');
plan :skip-all('rak-pty is not built') unless $pty.x;
plan 5;

# Typed into a real session: each item is typed, then Enter, after its pause.
sub session(*@typed) {
    my $json = $*TMPDIR.add("irak-tem-pty-{$*PID}.json");
    LEAVE try $json.unlink;
    my sub sh-quote(Str:D $s) { "'" ~ $s.subst("'", q['\''], :g) ~ "'" }
    my $keys = 'sleep 4; ' ~ @typed.map(-> $t {
        $t ~~ Pair
          ?? "printf {sh-quote $t.key}; sleep {$t.value}; "
          !! "printf '%s\\r' {sh-quote $t}; sleep 2.5; "
    }).join ~ "printf '\\004'; sleep 1";
    my $rak = $root.add('rak');
    my $p = run 'sh', '-c', "($keys) | timeout 90 script -qec '$rak' /dev/null", :out, :err,
      :env(%*ENV, IRAK_TEM => 1, RAK_PAGER => '', RAKUDO_IRAK_TRANSCRIPT => ~$json);
    my $screen = $p.out.slurp(:close);
    $p.err.slurp(:close);
    ($screen, |($json.e ?? Rakudo::Internals::JSON.from-json($json.slurp) !! ()))
}

sub plain(Str:D $s) { $s.subst(/ \e '[' <[0..9;?]>* <[a..zA..Z]> /, '', :g) }

subtest 'output goes into the transcript' => {
    my ($screen, @e) = session
      q「/bin/sh -c 'test -t 1 && echo on-a-tty; printf "\033[31mred\033[0m\n"'」,
      q[/bin/sh -c 'exit 3'],
      q[say 'after'];
    is @e.elems, 3, 'three submissions';
    is @e[0]<output>, "on-a-tty\n\e[31mred\e[0m\n", 'the command saw a terminal, colors kept';
    is @e[1]<status>, 3, 'its exit status';
    is @e[2]<output>, "after\n", 'irak goes on';
    my $copy = plain $screen.split("\e[?1049l").tail.subst("\r", '', :g);
    like $copy, / 'on-a-tty' \n 'red' /, 'in the scrollback copy too';
}

subtest '^C goes to the command' => {
    my $t0 = now;
    my ($screen, @e) = session '/bin/sleep 30', "\x03" => 1.5, q[say 'next'];
    ok now - $t0 < 25, 'it did not run its 30 seconds';
    is @e.elems, 2, 'two submissions';
    ok @e[0]<status>, 'the interrupted one failed';
    is @e[1]<output>, "next\n", 'irak goes on';
}

subtest 'a full-screen program gets the terminal' => {
    my ($screen, @e) = session
      q「/bin/sh -c 'echo before; printf "\033[?1049hFULLSCREEN"; sleep 0.5; printf "\033[?1049l"'」,
      q[say 'back'];
    is @e.elems, 2, 'two submissions';
    like @e[0]<output>, / ^ 'before' \n .* 'full screen' /, 'the transcript notes it';
    nok @e[0]<output>.contains('FULLSCREEN'), 'without what it drew';
    ok $screen.contains('FULLSCREEN'), 'which went to the terminal';
    is @e[1]<output>, "back\n", 'TEM comes back';
}

subtest 'a rak value fed to a command' => {
    my ($screen, @e) = session q[< b c a > | ^sort], q[say 'done'];
    is @e.elems, 2, 'two submissions';
    is @e[0]<output>, "a\nb\nc\n", 'its output goes into the transcript';
    is @e[1]<output>, "done\n", 'irak goes on';
}

subtest 'keys typed ahead reach the next prompt' => {
    my ($screen, @e) = session '/bin/sleep 4', "say 'typed'\r" => 4;
    is @e.elems, 2, 'two submissions';
    is @e[1]<source>.trim, "say 'typed'", 'the command did not read them';
    is @e[1]<output>, "typed\n", 'they ran as the next submission';
}
