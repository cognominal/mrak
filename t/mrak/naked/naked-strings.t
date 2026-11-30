# Naked strings, their juxtaposition and the `->` method arrow (plan layer 1,
# step 1). A `.t` file under mrak is rak, so the rak forms are written inline; the
# same text in a `.raku` file, or under `mutsu`, must stay Raku.
use Test;

plan 15;

sub count(*@a) { @a.elems }

is (say-what), 'say-what', 'an unknown word is a naked string';
is count(foo bar baz), 3, 'juxtaposed naked words are separate arguments';
is (count foo bar), 2, 'juxtaposition in a listop call';
my @a = foo bar;
is @a.elems, 2, 'juxtaposition in an assignment list';
is (foo bar)->elems, 2, 'juxtaposition in a parenthesized list';
is @a->join(q{-}), 'foo-bar', '-> calls a method';
is (toto eq toto), True, 'a word infix wins over juxtaposition';
is count(Int), 1, 'a type is no naked string';
is (pi > 3), True, 'a setting term is no naked string';
my $known = 5;
sub later { 'called' }
is later, 'called', 'a sub declared before is called';
my $r = 0;
for 1..2 -> $x { $r += $x }
is $r, 3, 'a pointy block still parses';

# The gate: the same text as Raku.
my $raku = $*TMPDIR.add("mrak-naked-{$*PID}.raku");
LEAVE $raku.unlink if $raku.defined;
$raku.spurt: 'say foo';
my $p = run $*EXECUTABLE, $raku, :out, :err;
nok $p.out.slurp(:close).contains('foo'), 'a .raku file under mrak has no naked strings';
ok $p.err.slurp(:close).contains('Undeclared'), '... it reports an undeclared routine';

my $mutsu = $*EXECUTABLE.sibling('mutsu');
$p = run $mutsu, '-e', 'say (1,2)->elems', :out, :err, :env(%*ENV.grep(*.key ne 'MRAK_MODE').hash);
$p.out.slurp(:close);
ok $p.err.slurp(:close).contains('->'), 'mutsu -e keeps rejecting -> as a postfix';
$p = run $mutsu, '-e', 'print foo bar', :out, :err, :env(%*ENV, MRAK_MODE => '1').hash;
is $p.out.slurp(:close), 'foobar', 'MRAK_MODE=1 makes mutsu -e rak';
