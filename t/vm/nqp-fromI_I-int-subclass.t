use Test;
use nqp;

plan 5;

class MyBytes is Int {
    method new(Int() $n) { nqp::fromI_I(nqp::decont($n), self) }
    method Int() { nqp::fromI_I(nqp::decont(self), Int) }
}

my $b = MyBytes.new(42);
ok $b ~~ MyBytes, 'nqp::fromI_I boxes into user Int subclass';
is +$b, 42, 'boxed Int subclass preserves numeric value';

my $plain = $b.Int;
ok $plain ~~ Int, 'nqp::fromI_I with Int returns Int';
ok !($plain ~~ MyBytes), 'unboxed Int is no longer the subclass';
is $plain, 42, 'unboxed Int keeps numeric value';
