use Test;

# A twigil-less attribute (`has $x`) is reached as `$x` too, and a
# read-modify-write through that name updates the attribute. mutsu used to
# lose every write whose right side read `$x` (`$x += 2`, `$x = $x + 1`,
# `$x++`): only `$x = 9` reached `$!x`.

plan 6;

class A {
    has $x = 3;
    method plus-eq  { $x += 2; $!x }
    method self-ref { $x = $x + 1; $!x }
    method postinc  { $x++; $!x }
    method concat   { $x ~= 'b'; $!x }
}
class N { has int $x = 3; method m { $x += 2; $!x } }
class R { has $x = 3; method m { $!x += 2; $x } }

is A.new.plus-eq, 5, '$x += 2 reaches $!x';
is A.new.self-ref, 4, '$x = $x + 1 reaches $!x';
is A.new.postinc, 4, '$x++ reaches $!x';
is A.new.concat, '3b', '$x ~= reaches $!x';
is N.new.m, 5, 'so does it on a native int attribute';
is R.new.m, 5, 'and $!x += 2 is seen as $x';
