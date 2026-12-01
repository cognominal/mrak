// One interpreter per worker. Terminating the worker discards the WASM
// instance, its Rust globals and an interpreter that may have trapped, so the
// rak switch (`forceRakMode`, a process-wide flag) is per worker: the page
// keeps one rak worker and one Raku worker side by side.

let repl;

self.onmessage = async ({ data }) => {
  const { id, action, code, pkgUrl, rak } = data;
  try {
    if (action === 'boot') {
      const bindings = await import(/* @vite-ignore */ pkgUrl);
      await bindings.default();
      if (rak) bindings.forceRakMode();
      repl = new bindings.Repl();
      self.postMessage({ id, ok: true });
    } else if (action === 'reset') {
      repl.reset();
      self.postMessage({ id, ok: true });
    } else if (action === 'line') {
      self.postMessage({ id, ok: true, result: JSON.parse(repl.evalLine(code)) });
    } else {
      self.postMessage({ id, ok: true, result: JSON.parse(repl.evalBlock(code)) });
    }
  } catch (error) {
    self.postMessage({ id, ok: false, error: String(error?.message ?? error) });
    self.close();
  }
};
