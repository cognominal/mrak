use Test;

plan 4;

my $sunk = 0;

class SinkTracker is Str {
    method sink(--> Nil) {
        $sunk++;
    }
}

sub make-tracked($text) {
    nqp::box_s(nqp::unbox_s($text), SinkTracker)
}

my &fresh = { make-tracked('hello') };
fresh();
is $sunk, 1, 'sinking a &code variable returning a fresh value invokes .sink';

my $x = fresh();
is $sunk, 1, 'storing the &code variable result does not invoke .sink';
is ~$x, 'hello', 'boxed Str subclass keeps string value';

my $stored = make-tracked('kept');
my &container-block = { $stored };
container-block();
is $sunk, 1, 'block returning a container does not invoke .sink when sunk';
