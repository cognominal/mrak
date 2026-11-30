use Test;

# rak's TOML reader, the subset the irak config file needs
# (rak-plans/features/tem.md#decisions).

plan 10;

sub toml($text) { Rakudo::Internals::RakTOML.decode($text, 'test.toml') }

is-deeply toml(q:to/END/), %(fold => 3, leave => 'folded', color => False), 'settings';
    # a comment
    fold  = 3       # and another
    leave = 'folded'
    color = false
    END

is-deeply toml(q:to/END/),
    [keys.input]
    transcript = ['alt+k', "shift+pgup"]
    pager = [
      'alt+o',   # spread over lines
    ]
    [keys.transcript]
    pager = ['p']
    END
  %(keys => %(input => %(transcript => ['alt+k', 'shift+pgup'], pager => ['alt+o']),
              transcript => %(pager => ['p']))),
  'tables, dotted headers and arrays';

is-deeply toml('a.b = 1' ~ "\n" ~ '"c d" = -1_000'), %(a => %(b => 1), 'c d' => -1000),
  'dotted and quoted keys, signed integers with underscores';
is toml(Q{s = "tab\there \"q\" \u00e9"})<s>, "tab\there \"q\" é", 'basic string escapes';
is toml(Q{s = 'C:\path'})<s>, 'C:\path', 'literal strings keep backslashes';
is-deeply toml(''), %(), 'an empty file';

throws-like { toml("a = 1\na = 2") }, Exception,
  message => /'test.toml' .* 'line 2' .* 'duplicate key'/, 'a duplicate key, with its line';
throws-like { toml("a = yes") }, Exception, message => /'expected a value'/,
  'a bare word is not a value';
throws-like { toml("s = 'open") }, Exception, message => /'unterminated string'/,
  'an unterminated string';
throws-like { toml("[[tables]]") }, Exception, message => /'not supported'/,
  'arrays of tables are not supported yet';

# vim: expandtab shiftwidth=4 ft=raku
