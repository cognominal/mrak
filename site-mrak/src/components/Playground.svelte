<script>
  import { onMount } from 'svelte';
  import { examples } from '../lib/examples.js';
  import { Interpreter } from '../lib/interpreter.js';
  import Output from './Output.svelte';

  const rak = new Interpreter({ rak: true });
  const raku = new Interpreter({ rak: false });

  let current = $state(examples[0]);
  let code = $state(examples[0].code);
  let compare = $state(true);
  let booted = $state(false);
  let busy = $state(false);
  let rakResult = $state(null);
  let rakuResult = $state(null);
  let edited = $derived(code !== current.code);

  onMount(() => {
    rak.boot().then(() => {
      booted = true;
      run();
    }, () => {});
    raku.boot().catch(() => {});
    return () => {
      rak.stop();
      raku.stop();
    };
  });

  function pick(example) {
    current = example;
    code = example.code;
    run();
  }

  async function run() {
    busy = true;
    rakResult = rakuResult = null;
    const runs = [rak.runFresh(code).then(r => (rakResult = r))];
    if (compare) runs.push(raku.runFresh(code).then(r => (rakuResult = r)));
    await Promise.all(runs);
    busy = false;
  }

  function onkeydown(event) {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      run();
    } else if (event.key === 'Tab' && !event.shiftKey) {
      // Indent instead of leaving the editor; Shift+Tab still moves focus.
      event.preventDefault();
      const el = event.currentTarget;
      const { selectionStart: s, selectionEnd: e } = el;
      code = code.slice(0, s) + '    ' + code.slice(e);
      requestAnimationFrame(() => el.setSelectionRange(s + 4, s + 4));
    }
  }
</script>

<div class="layout">
  <aside>
    <h2>Examples</h2>
    <ol>
      {#each examples as example}
        <li>
          <button class:active={current.id === example.id} onclick={() => pick(example)}>
            {example.title}
          </button>
        </li>
      {/each}
    </ol>
  </aside>

  <div class="work">
    <div class="intro">
      <h2>{current.title}{#if edited}<span class="edited">edited</span>{/if}</h2>
      <p>{current.blurb}</p>
    </div>

    <div class="editor">
      <textarea
        bind:value={code}
        {onkeydown}
        spellcheck="false"
        autocapitalize="off"
        autocomplete="off"
        aria-label="rak program"
        rows={Math.max(6, code.split('\n').length + 1)}
      ></textarea>
      <div class="bar">
        <button class="run" onclick={run} disabled={busy}>
          {booted ? (busy ? 'Running…' : 'Run') : 'Loading mrak…'}
        </button>
        <span class="hint">Ctrl+Enter</span>
        <label class="compare">
          <input type="checkbox" bind:checked={compare} /> compare with plain Raku
        </label>
        {#if edited}
          <button class="link" onclick={() => (code = current.code)}>Restore</button>
        {/if}
      </div>
    </div>

    <div class="outputs" class:single={!compare}>
      <Output label="mrak — rak mode" tone="rak" result={rakResult} {busy} />
      {#if compare}
        <Output label="mutsu — the same text as Raku" tone="raku" result={rakuResult} {busy} />
      {/if}
    </div>
    {#if compare}
      <p class="note">
        Both panes run the same WebAssembly module. Only the left instance has rak mode switched on,
        which is mrak's gate: a <code>.raku</code> file never sees rak syntax.
      </p>
    {/if}
  </div>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: 200px 1fr;
    gap: 24px;
    align-items: start;
  }
  @media (max-width: 760px) {
    .layout { grid-template-columns: 1fr; }
  }
  aside h2 {
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--muted);
    margin: 4px 0 8px;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  @media (max-width: 760px) {
    ol { flex-direction: row; flex-wrap: wrap; gap: 6px; }
  }
  aside button {
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    color: var(--text);
    padding: 6px 10px;
    border-radius: 6px;
  }
  aside button:hover { background: var(--surface-2); }
  aside button.active {
    background: var(--surface-2);
    box-shadow: inset 3px 0 0 var(--accent);
    font-weight: 600;
  }
  .work { min-width: 0; }
  .intro h2 {
    margin: 0 0 4px;
    font-size: 1.3rem;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .edited {
    font-size: 0.7rem;
    font-weight: 500;
    color: var(--muted);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 1px 8px;
  }
  .intro p {
    margin: 0 0 14px;
    color: var(--muted);
    max-width: 70ch;
  }
  .editor {
    background: var(--code-bg);
    border-radius: var(--radius);
    overflow: hidden;
  }
  textarea {
    display: block;
    width: 100%;
    border: none;
    resize: vertical;
    background: transparent;
    color: var(--code-text);
    font-size: 0.92rem;
    line-height: 1.6;
    padding: 14px 16px;
    tab-size: 4;
    outline: none;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-top: 1px solid #ffffff1a;
    color: #b9b4a8;
    font-size: 0.85rem;
  }
  .run {
    background: var(--accent);
    color: var(--accent-text);
    border: none;
    border-radius: 6px;
    padding: 6px 18px;
    font-weight: 600;
  }
  .run:disabled { opacity: 0.6; cursor: progress; }
  .compare {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }
  .link {
    background: none;
    border: none;
    color: inherit;
    text-decoration: underline;
    padding: 0;
  }
  .outputs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    margin-top: 14px;
  }
  .outputs.single { grid-template-columns: 1fr; }
  @media (max-width: 760px) {
    .outputs { grid-template-columns: 1fr; }
  }
  .note {
    color: var(--muted);
    font-size: 0.88rem;
    margin: 10px 0 0;
  }
</style>
