use Test;

plan 2;

throws-like { EVAL '$_ = 1; .' }, X::Syntax::Malformed,
    'lone . in statement context throws X::Syntax::Malformed';
throws-like { EVAL 'my $x = (.)' }, X::Syntax::Malformed,
    'lone . before closing paren throws X::Syntax::Malformed';
