<script>
  /** @type {{ label: string, tone: 'rak' | 'raku', result: { output: string, failed: boolean } | null, busy: boolean }} */
  let { label, tone, result, busy } = $props();
</script>

<section class="pane {tone}" aria-live="polite">
  <h3>
    <span class="dot"></span>{label}
    {#if busy}<span class="status">running…</span>
    {:else if result}<span class="status" class:bad={result.failed}>{result.failed ? 'error' : 'ok'}</span>{/if}
  </h3>
  <pre class:bad={result?.failed}>{result ? result.output || '(no output)' : ' '}</pre>
</section>

<style>
  .pane {
    background: var(--surface);
    border: 1px solid var(--border);
    border-top: 3px solid var(--tone);
    border-radius: var(--radius);
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .rak { --tone: var(--rak); }
  .raku { --tone: var(--raku); }
  h3 {
    margin: 0;
    padding: 8px 12px;
    font-size: 0.85rem;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
    border-bottom: 1px solid var(--border);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--tone);
  }
  .status {
    margin-left: auto;
    font-weight: 500;
    color: var(--ok);
  }
  .status.bad { color: var(--err); }
  pre {
    margin: 0;
    padding: 12px;
    font-size: 0.88rem;
    white-space: pre-wrap;
    word-break: break-word;
    flex: 1;
    min-height: 6em;
  }
  pre.bad { color: var(--err); }
</style>
