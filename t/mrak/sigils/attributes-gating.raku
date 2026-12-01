# In a .raku source, `#.x` and `#!x` stay comments: rak's sigiled attributes
# exist only in rak mode.
use Test;

plan 2;

class C {
    has $.x = 1; #.y
    method m { 42 #!x
    }
}
is C.new.x, 1, '#.y after a declaration is a comment';
is C.new.m, 42, '#!x is a comment';
