use Test;

plan 5;

my class C { ... }
my class C {
    my $I = 5;
    method m() { $I }
}

my class D { ... }
my class D {
    my $I = 7;
    our $O = 8;
    method m() { "$I:$O" }
}

my class E { ... }
class E {
    my $I = 9;
    our $O = 10;
    method m() { "$I:$O" }
}

# A `use` after the stubbed classes forces the BEGIN prologue to split their
# bodies into `Stmt::PackageRuntimeBody`.
use Test;

is C.m, 5, 'stubbed my class keeps body my lexical after BEGIN prologue split';
is D.m, '7:8', 'stubbed my class keeps body my and our variables after split';
is $D::O, 8, 'stubbed my class our variable is visible under class package';
is E.m, '9:10', 'non-my completion of my class stub keeps body my and our variables';

{
    my $a = do {
        my class G { ... }
        my class G { my $v = 'first'; method v() { $v } }
        G.v;
    };
    my $b = do {
        my class G { ... }
        my class G { my $v = 'second'; method v() { $v } }
        G.v;
    };
    is "$a/$b", 'first/second', 'sibling blocks with stubbed my classes stay isolated';
}
