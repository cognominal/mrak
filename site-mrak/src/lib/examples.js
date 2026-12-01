// The playground's programs. Each one shows a rak feature mrak implements
// today (mrak-docs/plan.md, layer 1); the page runs it as rak and, beside it,
// the same text as plain Raku, so the difference is the demonstration.

export const examples = [
  {
    id: 'naked',
    title: 'Naked strings',
    blurb:
      'An unknown word is a string, as in a shell. Raku would look for a routine called hello and fail at compile time.',
    code: `say hello world;
my @colors = red green blue;
say @colors.elems(), ' colors: ', @colors.join(', ');`,
  },
  {
    id: 'juxtaposition',
    title: 'Juxtaposition',
    blurb:
      'Words written side by side are separate arguments, like a command line. A word infix such as eq still wins.',
    code: `sub count(*@args) { @args.elems() }
say count(alpha beta gamma delta);
say toto eq toto;
say (pi > 3), ' — pi is still pi';`,
  },
  {
    id: 'arrow',
    title: 'The -> method arrow',
    blurb:
      'rak spells a method call -> as well as a dot, which reads well in long chains. Raku rejects -> as a postfix.',
    code: `my @w = alpha beta gamma;
say @w->map(*->uc)->join(q{ });
say (1..10)->grep(* %% 2)->map(* ** 2)->sum;`,
  },
  {
    id: 'dotty',
    title: 'Dotty subscripts',
    blurb:
      'A dot followed by a name, a quoted string or a number indexes into a hash or an array, so data reads like a path. That is why a method call is spelled -> (or keeps its parentheses) in rak.',
    code: `my %conf = name => 'mrak',
            host => { lang => 'Rust', vm => 'bytecode' },
            tags => [<shell raku wasm>];
say %conf.name;
say %conf.host.lang;
say %conf.tags.2;
my $k = 'vm';
say %conf.host."$k";`,
  },
  {
    id: 'topic',
    title: 'Leading dots on the topic',
    blurb:
      'Inside given or for, .name subscripts $_ and ->name calls a method on it.',
    code: `given { user => 'cog', groups => [<wheel dev>] } {
    say .user;
    say .groups.1;
    say ->elems, ' keys';
}`,
  },
  {
    id: 'still-raku',
    title: 'Still Raku',
    blurb:
      'Everything else is Raku: classes, pointy blocks, junctions, the lot. A method call with parentheses stays one, so this prints the same both ways.',
    code: `class Point { has $.x; has $.y; method norm { sqrt $.x² + $.y² } }
say Point.new(x => 3, y => 4).norm();
for 1..3 -> $n { say "$n: ", '*' x $n }
say so 3 == any(1, 2, 3);`,
  },
];
