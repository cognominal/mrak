use Test;

plan 6;

class CountIter does Iterator {
    has @.items;
    has $!idx = 0;

    method pull-one() {
        $!idx < @!items.elems ?? @!items[$!idx++] !! IterationEnd
    }
}

sub make-seq(@items) {
    Seq.new(CountIter.new(:@items))
}

is-deeply make-seq(<b a c>).List, ('b', 'a', 'c'),
    'Seq.new with user Iterator preserves pull-one elements on .List';
is-deeply make-seq(<x y z>).head(2).List, ('x', 'y'),
    'Seq.new with user Iterator supports lazy .head(n)';
is-deeply sort(make-seq(<b a c>)).List, ('a', 'b', 'c'),
    'sort(Seq.new(UserIterator)) reifies and sorts elements';
is-deeply reverse(make-seq(<a b c>)).List, ('c', 'b', 'a'),
    'reverse(Seq.new(UserIterator)) reifies and reverses elements';
is-deeply make-seq(<a b c>).rotate.List, ('b', 'c', 'a'),
    'Seq.new(UserIterator).rotate reifies and rotates elements';

class SubIter is CountIter { }
is-deeply Seq.new(SubIter.new(:items(<m n>))).List, ('m', 'n'),
    'subclass of user Iterator class also works with Seq.new';
