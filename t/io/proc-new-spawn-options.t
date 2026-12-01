use Test;

plan 6;

# Proc.new(:in, :out, :err) + .spawn
{
    my $p = Proc.new(:in, :out, :err);
    my $ok = $p.spawn($*EXECUTABLE, '-e', 'say "got:" ~ $*IN.slurp.trim');
    ok $ok, 'Proc.new(:in, :out, :err).spawn returns True';
    $p.in.print("hello\n");
    $p.in.close;
    is $p.out.slurp(:close).trim, 'got:hello', 'Proc.spawn writes to .in and reads from .out';
    is $p.exitcode, 0, 'Proc.exitcode is 0 after successful spawn';
}

# Proc.new(:in('-'), :out, :err('-')) inherits stdin/stderr without capturing stdin
{
    my $p = Proc.new(:in('-'), :out, :err('-'));
    my $ok = $p.spawn($*EXECUTABLE, '-e', 'say "direct"');
    ok $ok, 'Proc.new(:in("-"), :out, :err("-")).spawn succeeds';
    is $p.out.slurp(:close).trim, 'direct', 'stdout captured while stdin/stderr inherited';
}

# Subclass of Proc preserves subclass attributes and spawn options
{
    class MyProc is Proc {
        has $.tag is rw = 'ok';
    }
    my $p = MyProc.new(:out, :tag('custom'));
    $p.spawn($*EXECUTABLE, '-e', 'say "sub"');
    is "{$p.tag}:{$p.out.slurp(:close).trim}", 'custom:sub',
        'Proc subclass preserves own attributes and constructor spawn options';
}
