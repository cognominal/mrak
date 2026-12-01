<script>
  import Playground from './components/Playground.svelte';
  import Repl from './components/Repl.svelte';

  const tabs = [
    { id: 'playground', label: 'Playground' },
    { id: 'irak', label: 'irak session' },
  ];
  const fromHash = () => (location.hash === '#irak' ? 'irak' : 'playground');
  let tab = $state(fromHash());

  function select(id) {
    tab = id;
    history.replaceState(null, '', id === 'playground' ? location.pathname : `#${id}`);
  }
</script>

<svelte:window onhashchange={() => (tab = fromHash())} />

<header>
  <div class="wrap">
    <h1><span class="m">m</span>rak</h1>
    <p class="tagline">
      <strong>rak</strong> is Raku that types like a shell. <strong>mrak</strong> is a second
      implementation of it, on <a href="https://github.com/tokuhirom/mutsu">mutsu</a>, a Raku
      interpreter in Rust — compiled here to WebAssembly. Nothing leaves your browser.
    </p>
  </div>
</header>

<nav class="wrap" aria-label="Views">
  {#each tabs as t}
    <button class:active={tab === t.id} aria-current={tab === t.id} onclick={() => select(t.id)}>
      {t.label}
    </button>
  {/each}
</nav>

<main class="wrap">
  <!-- Both views stay mounted so an irak session survives a trip to the playground. -->
  <div hidden={tab !== 'playground'}><Playground /></div>
  <div hidden={tab !== 'irak'}><Repl /></div>
</main>

<footer class="wrap">
  mrak is early: it has rak's naked strings, juxtaposition, the <code>-&gt;</code> arrow and
  dotty subscripts so far. The shell runtime (commands, pipelines, redirection) runs nowhere
  near a browser yet. Source: <a href="https://github.com/cognominal/mrak">cognominal/mrak</a>.
</footer>

<style>
  .wrap {
    max-width: 1100px;
    margin: 0 auto;
    padding: 0 16px;
  }
  header {
    border-bottom: 1px solid var(--border);
    padding: 28px 0 20px;
  }
  h1 {
    font: 700 2.4rem/1 var(--mono);
    margin: 0 0 10px;
    letter-spacing: -0.02em;
  }
  .m { color: var(--accent); }
  .tagline {
    margin: 0;
    max-width: 62ch;
    color: var(--muted);
  }
  .tagline strong { color: var(--text); }
  nav {
    display: flex;
    gap: 4px;
    margin-top: 18px;
    margin-bottom: 18px;
  }
  nav button {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    padding: 6px 14px;
    border-radius: 999px;
  }
  nav button.active {
    background: var(--text);
    color: var(--bg);
    border-color: var(--text);
  }
  footer {
    color: var(--muted);
    font-size: 0.9rem;
    margin-top: 40px;
    padding-top: 16px;
    padding-bottom: 32px;
    border-top: 1px solid var(--border);
  }
</style>
