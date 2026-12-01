<script>
  import { onMount, tick } from 'svelte';
  import { Interpreter, looksLikeError } from '../lib/interpreter.js';

  // A long-lived rak session: declarations persist from one line to the next,
  // and an unbalanced line waits for its continuation, as in irak.
  const session = new Interpreter({ rak: true });

  let entries = $state([]);
  let line = $state('');
  let pending = $state(false);
  let busy = $state(false);
  let ready = $state(false);
  let history = [];
  let cursor = 0;
  let log;
  let input;

  const starters = ['my @w = foo bar baz', '@w->elems', 'my %h = a => { b => 42 }', '%h.a.b', '@w->map(*->uc)'];

  onMount(() => {
    session.boot().then(() => (ready = true), () => {});
    return () => session.stop();
  });

  async function submit(text = line) {
    if (busy) return;
    entries.push({ kind: 'in', text, cont: pending });
    if (text.trim()) history.push(text);
    cursor = history.length;
    line = '';
    busy = true;
    try {
      const { output, incomplete } = await session.run(text, 'line');
      pending = incomplete;
      const out = output.replace(/\n+$/, '');
      if (out) entries.push({ kind: 'out', text: out, bad: looksLikeError(out) });
    } catch (e) {
      entries.push({ kind: 'out', text: `(session lost: ${e.message}; starting a new one)`, bad: true });
      pending = false;
    }
    busy = false;
    await tick();
    log?.scrollTo({ top: log.scrollHeight });
    input?.focus();
  }

  async function restart() {
    session.stop();
    entries = [];
    pending = false;
    ready = false;
    await session.boot();
    ready = true;
  }

  function onkeydown(event) {
    if (event.key === 'Enter') {
      event.preventDefault();
      submit();
    } else if (event.key === 'ArrowUp' && cursor > 0) {
      event.preventDefault();
      line = history[--cursor];
    } else if (event.key === 'ArrowDown' && cursor < history.length) {
      event.preventDefault();
      line = history[++cursor] ?? '';
    }
  }
</script>

<div class="intro">
  <p>
    A session in rak mode: each line runs in the same interpreter, so what you declare stays.
    An unclosed bracket waits for the next line. This is mutsu's REPL core, not yet irak's
    tables, topics and pipelines.
  </p>
  <div class="starters">
    {#each starters as s}
      <button onclick={() => submit(s)} disabled={!ready || busy}><code>{s}</code></button>
    {/each}
    <button class="restart" onclick={restart}>New session</button>
  </div>
</div>

<div class="term" bind:this={log} onclick={() => input?.focus()} role="presentation">
  {#if !entries.length}
    <div class="muted">{ready ? 'mrak session ready.' : 'Loading mrak…'}</div>
  {/if}
  {#each entries as e}
    {#if e.kind === 'in'}
      <div class="in"><span class="prompt">{e.cont ? '*' : '>'}</span>{e.text}</div>
    {:else}
      <pre class="out" class:bad={e.bad}>{e.text}</pre>
    {/if}
  {/each}
  <div class="in live">
    <span class="prompt">{pending ? '*' : '>'}</span>
    <input
      bind:this={input}
      bind:value={line}
      {onkeydown}
      disabled={!ready}
      spellcheck="false"
      autocapitalize="off"
      autocomplete="off"
      aria-label="rak line"
    />
  </div>
</div>

<style>
  .intro p {
    color: var(--muted);
    margin: 0 0 12px;
    max-width: 70ch;
  }
  .starters {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 12px;
  }
  .starters button {
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--text);
    border-radius: 6px;
    padding: 3px 10px;
    font-size: 0.85rem;
  }
  .starters .restart {
    margin-left: auto;
    background: none;
  }
  .term {
    background: var(--code-bg);
    color: var(--code-text);
    border-radius: var(--radius);
    padding: 14px 16px;
    font: 0.92rem/1.6 var(--mono);
    height: 26rem;
    overflow-y: auto;
    cursor: text;
  }
  .muted { color: #8b867b; }
  .in { display: flex; gap: 10px; white-space: pre-wrap; }
  .prompt { color: var(--rak); user-select: none; }
  .out {
    margin: 0 0 4px;
    padding-left: 20px;
    font: inherit;
    white-space: pre-wrap;
    word-break: break-word;
    color: #cfcabe;
  }
  .out.bad { color: #f08a80; }
  input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    color: inherit;
    font: inherit;
    padding: 0;
  }
</style>
