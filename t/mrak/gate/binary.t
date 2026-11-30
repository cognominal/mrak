# The `mrak` binary runs mutsu's command line (ADR mrak-0003). Which syntax each
# source gets is pinned by the gate's unit tests (src/parser/rak/mod.rs) and by each
# rak feature's gating test.
use Test;

plan 3;

is $*EXECUTABLE.basename, 'mrak', 'a .t file runs under mrak';

my $p = run $*EXECUTABLE, '-e', 'print 6 * 7', :out;
is $p.out.slurp(:close), '42', 'mrak -e runs a program';

$p = run $*EXECUTABLE, '-e', 'print EVAL q[1 + 1]', :out;
is $p.out.slurp(:close), '2', 'mrak -e runs an EVAL';
