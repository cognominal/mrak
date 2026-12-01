use Test;
use nqp;

plan 14;

my class Sentinel { }

sub named-default(Mu :$stdin is raw = Sentinel) {
    ($stdin =:= Sentinel, nqp::eqaddr($stdin, Sentinel), $stdin.VAR.^name)
}
is-deeply named-default(), (True, 1, 'Sentinel'),
    'named is raw default binds directly without Scalar container';
is-deeply named-default(:stdin(Sentinel)), (True, 1, 'Sentinel'),
    'named is raw supplied literal binds directly without Scalar container';

sub pos-default(Mu $x is raw = Sentinel) {
    ($x =:= Sentinel, nqp::eqaddr($x, Sentinel), $x.VAR.^name)
}
is-deeply pos-default(), (True, 1, 'Sentinel'),
    'positional is raw default binds directly without Scalar container';

sub named-omitted(Mu :$x is raw) {
    ($x =:= Mu, nqp::eqaddr($x, Mu), $x.VAR.^name)
}
is-deeply named-omitted(), (True, 1, 'Mu'),
    'omitted optional named is raw binds type object without Scalar container';

sub pos-omitted(Mu $x? is raw) {
    ($x =:= Mu, nqp::eqaddr($x, Mu), $x.VAR.^name)
}
is-deeply pos-omitted(), (True, 1, 'Mu'),
    'omitted optional positional is raw binds type object without Scalar container';

my $v = 1;
sub named-mutable(:$x is raw = 0) { $x = 2 }
named-mutable(:x($v));
is $v, 2, 'named is raw supplied variable still aliases caller container';

dies-ok { sub nro(:$x is raw = 42) { $x = 99 }; nro() },
    'writing through non-container is raw named default dies';
dies-ok { sub pro($x is raw = 42) { $x = 99 }; pro() },
    'writing through non-container is raw positional default dies';

class C {
    method m(Mu :$stdin is raw = Sentinel) {
        ($stdin =:= Sentinel, nqp::eqaddr($stdin, Sentinel), $stdin.VAR.^name)
    }
    method m-omit(Mu :$x is raw) {
        ($x =:= Mu, nqp::eqaddr($x, Mu), $x.VAR.^name)
    }
    method m-nonconst(Mu :$x is raw = Sentinel.WHAT) {
        ($x =:= Sentinel, nqp::eqaddr($x, Sentinel), $x.VAR.^name)
    }
}
is-deeply C.m(), (True, 1, 'Sentinel'),
    'method named is raw constant default binds without Scalar container';
is-deeply C.m-omit(), (True, 1, 'Mu'),
    'method omitted optional named is raw binds without Scalar container';
is-deeply C.m-nonconst(), (True, 1, 'Sentinel'),
    'method named is raw non-constant default binds without Scalar container';

# Also check Proc.Numeric and Proc.Bool on a live spawned Proc
my $p = Proc.new(:out, :err);
$p.spawn('true');
ok ?$p, 'Proc.Bool works cleanly for spawned Proc';
is +$p, 0, 'Proc.Numeric works cleanly for spawned Proc';

my $fail = Proc.new(:in, :out, :err);
$fail.spawn('false');
ok !?$fail, 'Proc.Bool is False on live failing Proc';
