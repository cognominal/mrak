use Test;

plan 6;

my $two = val('2');
isa-ok $two, IntStr, 'val("2") builds an IntStr allomorph';

is-deeply [10, 20, 30].head($two).List, (10, 20),
    'Array.head accepts IntStr count';
is-deeply (10, 20, 30).head($two).List, (10, 20),
    'List.head accepts IntStr count';
is-deeply [10, 20, 30].tail($two).List, (20, 30),
    'Array.tail accepts IntStr count';
is-deeply (10, 20, 30).tail($two).List, (20, 30),
    'List.tail accepts IntStr count';

my $lazy = (1..Inf).map(* * 10);
is-deeply $lazy.head($two).List, (10, 20),
    'lazy Seq.head accepts IntStr count without reifying infinity';
