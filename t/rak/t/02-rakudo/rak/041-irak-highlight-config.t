use Test;

# The irak config file's [highlight] table (rak-plans/features/highlight.md#the-config-file):
# irak writes the built-in codes into it on its first start, reads the
# colors of the input field from it, and notes a bad entry.

plan 6;

my $rak    = $*PROGRAM.absolute.IO.parent(4).add('rak');
my $root   = $*TMPDIR.add("irak-highlight-{$*PID}");
my $config = $root.add('config');
my $file   = $config.add('rak/irak.toml');
$config.add('rak').mkdir;
LEAVE { run 'rm', '-rf', ~$root }

# an irak session that submits `say 1`; its screen and its notes
my sub session() {
    my $keys = 'sleep 3; printf \'say 1\r\'; sleep 2; printf \'\004\'; sleep 1';
    my $p = run 'sh', '-c', "($keys) | timeout 60 script -qec '$rak' /dev/null",
      :out, :err, :env(%*ENV, IRAK_TEM => 0, RAK_PAGER => '',
        XDG_CONFIG_HOME => ~$config, XDG_STATE_HOME => ~$root.add('state'));
    $p.err.slurp(:close);
    $p.out.slurp(:close)
}

$file.spurt: "fold = 3\n";
session;
my $toml = $file.slurp;
ok $toml.starts-with("fold = 3\n"), 'the settings already there are kept';
like $toml, / ^^ '[highlight]' \n 'keyword' \h+ '= "1;3;95"' /,
  'the first start writes the built-in codes as [highlight]';
session;
is $file.slurp, $toml, 'a later start leaves the table alone';

$file.spurt: $toml.subst(/ ^^ 'routine' \N+ /, 'routine = "7;35"');
ok session().contains("\e[7;35msay"), 'the input field takes its colors from the table';

$file.spurt: $toml.subst(/ ^^ 'routine' \N+ /, 'routine = "38;5;12"') ~ "bogus = \"1\"\n";
my $screen = session;
ok $screen.contains('highlight.routine must be SGR parameters of the 16 colors'),
  'a 256-color value is noted';
ok $screen.contains('highlight.bogus is not a class'), 'an unknown class is noted';
