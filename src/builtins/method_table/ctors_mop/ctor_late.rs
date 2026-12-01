//! Late rows of the constructors and of `Failure.handled` (ADR-11276 §9.141).
//! They were the by-name match of `dispatch_new_and_constructors`.
//!
//! - `Range.new($min, $max)`;
//! - `IO::ArgFiles.new(@files)`;
//! - `Failure.handled`, read or set;
//! - `new-from-pairs` of the `Set`/`Mix` kinds (`Bag`'s rows are in
//!   `any_coerce_late`);
//! - `Mu`'s `new` and `bless`, which every other receiver reaches.
//!
//! Each is `OWNER_ONLY`. `call_method_with_values` reaches them by walking
//! the receiver's MRO for a late row, after the by-name cascades declined.
//! `Range.new` and `IO::ArgFiles.new` answer their own type object only; a
//! subclass is `Mu.new`'s.

use crate::builtins::method_table::{Handler, MethodRow, Named, RowFlags};
use crate::runtime::Interpreter;
use crate::value::{RuntimeError, Value, ValueView};

type Answer = Option<Result<Value, RuntimeError>>;

const CTOR: RowFlags = RowFlags::OWNER_ONLY
    .or(RowFlags::ANY_ARGS)
    .or(RowFlags::SLURPY)
    .or(RowFlags::ANY_NAMED)
    .or(RowFlags::JUNCTION_ARGS)
    .or(RowFlags::TYPE_OBJECT_OK);
const RAW_CTOR: RowFlags = CTOR.or(RowFlags::RAW_NAMED);

macro_rules! late {
    ($owner:literal, $name:literal, $handler:ident) => {
        late!($owner, $name, $handler, CTOR)
    };
    ($owner:literal, $name:literal, $handler:ident, $flags:expr) => {
        MethodRow {
            owner: $owner,
            name: $name,
            arity: 0,
            handler: Handler::Interp($handler),
            flags: $flags,
            named: &[],
        }
    };
}

pub(super) static ROWS: &[MethodRow] = &[
    late!("Range", "new", range_new),
    late!("IO::ArgFiles", "new", argfiles_new),
    late!("Proc", "new", proc_new),
    MethodRow {
        owner: "Failure",
        name: "handled",
        arity: 0,
        handler: Handler::Interp(handled),
        flags: RowFlags::OWNER_ONLY
            .or(RowFlags::ANY_ARGS)
            .or(RowFlags::SLURPY),
        named: &[],
    },
    late!("Set", "new-from-pairs", new_from_pairs),
    late!("SetHash", "new-from-pairs", new_from_pairs),
    late!("Mix", "new-from-pairs", new_from_pairs),
    late!("MixHash", "new-from-pairs", new_from_pairs),
    // Rakudo declares `new` on each of these classes; the answer is `Mu.new`'s
    // (`dispatch_new` builds the built-in value or the user subclass).
    late!("Array", "new", new, RAW_CTOR),
    late!("Backtrace", "new", new, RAW_CTOR),
    late!("Bag", "new", new, RAW_CTOR),
    late!("BagHash", "new", new, RAW_CTOR),
    late!("Complex", "new", new, RAW_CTOR),
    late!("Date", "new", new, RAW_CTOR),
    late!("DateTime", "new", new, RAW_CTOR),
    late!("Duration", "new", new, RAW_CTOR),
    late!("IO::Path", "new", new, RAW_CTOR),
    late!("Instant", "new", new, RAW_CTOR),
    late!("Int", "new", new, RAW_CTOR),
    late!("List", "new", new, RAW_CTOR),
    late!("Map", "new", new, RAW_CTOR),
    late!("Mix", "new", new, RAW_CTOR),
    late!("MixHash", "new", new, RAW_CTOR),
    late!("Num", "new", new, RAW_CTOR),
    late!("Pair", "new", new, RAW_CTOR),
    late!("Rat", "new", new, RAW_CTOR),
    late!("Seq", "new", new, RAW_CTOR),
    late!("Set", "new", new, RAW_CTOR),
    late!("SetHash", "new", new, RAW_CTOR),
    late!("Signature", "new", new, RAW_CTOR),
    late!("Semaphore", "new", new, RAW_CTOR),
    late!("Mu", "new", new, RAW_CTOR),
    late!("Mu", "bless", bless, RAW_CTOR),
];

/// The call's arguments, named ones after the positional ones.
// Cost: O(a), a = arguments of the call.
fn joined(args: &[Value], named: Named<'_>) -> Vec<Value> {
    let mut all = Vec::with_capacity(args.len() + named.pairs().len());
    all.extend(args.iter().cloned());
    all.extend(named.pairs().iter().cloned());
    all
}

/// Whether `target` is the type object `name` itself.
// Cost: O(1).
fn is_type(target: &Value, name: &str) -> bool {
    matches!(target.view(), ValueView::Package(n) if n.as_str() == name)
}

// Cost: O(a), a = arguments of the call.
fn range_new(_: &mut Interpreter, t: &Value, args: &[Value], named: Named<'_>) -> Answer {
    is_type(t, "Range").then(|| Interpreter::range_new_late(&joined(args, named)))
}

// Cost: O(f), f = files named.
fn argfiles_new(i: &mut Interpreter, t: &Value, args: &[Value], named: Named<'_>) -> Answer {
    is_type(t, "IO::ArgFiles").then(|| Ok(i.argfiles_new_late(&joined(args, named))))
}

// Cost: O(a + m), a = arguments passed to `Proc.new`, m = MRO length.
fn proc_new(interp: &mut Interpreter, t: &Value, args: &[Value], named: Named<'_>) -> Answer {
    let ValueView::Package(sym) = t.view() else {
        return None;
    };
    let is_proc = sym == crate::sym!("Proc")
        || sym.with_str(|name| {
            interp
                .class_mro(name)
                .iter()
                .any(|parent| *parent == crate::sym!("Proc"))
        });
    if !is_proc {
        return None;
    }
    let mut spawn_opts = Vec::new();
    let mut init_args = args.to_vec();
    for pair in named.pairs() {
        let is_spawn_opt = matches!(pair.view(), ValueView::Pair(k, _) if matches!(
            k.as_str(),
            "in" | "out"
                | "err"
                | "merge"
                | "bin"
                | "enc"
                | "chomp"
                | "nl-in"
                | "nl-out"
                | "cwd"
                | "env"
                | "out-buffer"
                | "win-verbatim-args"
        ));
        if is_spawn_opt {
            spawn_opts.push(pair.clone());
        } else {
            init_args.push(pair.clone());
        }
    }
    let proc_val = match interp.dispatch_new(t.clone(), init_args) {
        Ok(v) => v,
        Err(e) => return Some(Err(e)),
    };
    if !spawn_opts.is_empty()
        && let ValueView::Instance { attributes, .. } = proc_val.view()
    {
        attributes.write_keys(vec![(
            crate::symbol::Symbol::intern("spawn-opts"),
            Some(Value::array(spawn_opts)),
        )]);
    }
    Some(Ok(proc_val))
}

// Cost: O(1).
fn handled(_: &mut Interpreter, t: &Value, args: &[Value], _: Named<'_>) -> Answer {
    if !matches!(t.view(), ValueView::Instance { class_name, .. } if class_name == crate::sym!("Failure"))
    {
        return None;
    }
    Interpreter::failure_handled_late(t, args).map(Ok)
}

// Cost: O(p), p = pairs given.
fn new_from_pairs(i: &mut Interpreter, t: &Value, args: &[Value], named: Named<'_>) -> Answer {
    Some(i.dispatch_new_from_pairs(t, joined(args, named)))
}

// Cost: O(a) plus the class's construction (BUILD/TWEAK chain).
fn new(i: &mut Interpreter, t: &Value, args: &[Value], named: Named<'_>) -> Answer {
    Some(i.dispatch_new(t.clone(), joined(args, named)))
}

// Cost: O(a) plus the class's construction (BUILD/TWEAK chain).
fn bless(i: &mut Interpreter, t: &Value, args: &[Value], named: Named<'_>) -> Answer {
    Some(i.dispatch_bless_call(t, joined(args, named)))
}
