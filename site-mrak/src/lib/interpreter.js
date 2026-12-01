/** An mrak (or plain mutsu) interpreter living in its own worker. */

const pkgUrl = new URL(`${import.meta.env.BASE_URL}pkg/mutsu.js`, location.href).href;

export class Interpreter {
  /** @param {{ rak: boolean, timeLimitMs?: number }} options */
  constructor({ rak, timeLimitMs = 20_000 }) {
    this.rak = rak;
    this.timeLimitMs = timeLimitMs;
    this.worker = null;
    this.ready = null;
    this.pending = new Map();
    this.nextId = 0;
  }

  boot() {
    if (this.ready) return this.ready;
    this.worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
    this.worker.onmessage = ({ data }) => {
      const request = this.pending.get(data.id);
      if (!request) return;
      this.pending.delete(data.id);
      if (data.ok) request.resolve(data.result);
      else {
        request.reject(new Error(data.error));
        this.stop(new Error(data.error));
      }
    };
    this.worker.onerror = event => {
      event.preventDefault();
      this.stop(new Error(event.message || 'the worker failed'));
    };
    this.ready = this.#request({ action: 'boot', pkgUrl, rak: this.rak });
    this.ready.catch(() => {});
    return this.ready;
  }

  #request(message) {
    const id = ++this.nextId;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.worker.postMessage({ id, ...message });
    });
  }

  /** Run code; `action` is 'block' (a whole program) or 'line' (a REPL line). */
  async run(code, action = 'block') {
    await this.boot();
    const timer = setTimeout(() => this.stop(new Error('timed out')), this.timeLimitMs);
    try {
      return await this.#request({ action, code });
    } finally {
      clearTimeout(timer);
    }
  }

  /** A whole program with nothing carried over from earlier runs. */
  async runFresh(code) {
    try {
      await this.boot();
      await this.#request({ action: 'reset' });
      const { output } = await this.run(code);
      return { output: output.replace(/\n+$/, ''), failed: looksLikeError(output) };
    } catch (e) {
      return { output: `(the interpreter stopped: ${e.message})`, failed: true };
    }
  }

  async reset() {
    await this.boot();
    await this.#request({ action: 'reset' });
  }

  stop(reason = new Error('stopped')) {
    this.worker?.terminate();
    this.worker = null;
    this.ready = null;
    for (const request of this.pending.values()) request.reject(reason);
    this.pending.clear();
  }
}

export function looksLikeError(output) {
  return /(^|\n)(Error|Runtime error|Parse error):|===SORRY!===/.test(output);
}
