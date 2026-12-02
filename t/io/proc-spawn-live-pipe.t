use Test;

plan 6;

# 1-3. Lazy .out.lines and early .out.close on a long-running child
{
    my $p = Proc.new(:out);
    ok $p.spawn($*EXECUTABLE, '-e', 'say $_ for 1..100000'),
        'Proc.new(:out).spawn starts child';
    my @first = $p.out.lines.head(2).List;
    is-deeply @first, ['1', '2'], 'live Proc.out.lines yields prefix lazily';
    $p.out.close;
    $p.exitcode;
    pass 'closing Proc.out stops reading without hanging';
}

# 3-4. Live pipe chaining and concurrent .out.read in a start block
{
    my $p1 = Proc.new(:out);
    $p1.spawn($*EXECUTABLE, '-e', 'print "a\nb\n"');
    my $p2 = Proc.new(:in($p1.out), :out);
    $p2.spawn($*EXECUTABLE, '-e', 'print $*IN.slurp.uc');
    is $p2.out.slurp(:close), "A\nB\n", 'chaining $p1.out into $p2 :in works live';
    is $p2.exitcode, 0, 'downstream Proc exits cleanly after pipe closes';
    $p1.exitcode;
}

# 5. Concurrent read_bytes on live proc while finalizing downstream proc
{
    my $p1 = Proc.new(:out);
    $p1.spawn($*EXECUTABLE, '-e', 'print "hello\nworld\n"');
    my $p2 = Proc.new(:in, :out);
    $p2.spawn($*EXECUTABLE, '-e', 'print $*IN.slurp.uc');
    my $writer = start {
        while $p1.out.read(65536) -> $buf {
            last unless $buf;
            $p2.in.write($buf);
        }
        $p2.in.close;
    };
    my $out = $p2.out.slurp(:close);
    await $writer;
    $p1.exitcode;
    $p2.exitcode;
    is $out, "HELLO\nWORLD\n",
        'concurrent Proc.out.read relay does not deadlock with finalization';
}
