<script lang="ts">
  import type { Snippet } from "svelte";

  /** A group of related rows. `highlight` is for the one thing that needs attention now. */
  let { title = "", highlight = false, children }: { title?: string; highlight?: boolean; children: Snippet } = $props();
</script>

<section>
  {#if title}<h2>{title}</h2>{/if}
  <div class={["body", { highlight }]}>{@render children()}</div>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-1) var(--space-1);
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
    color: var(--color-muted);
  }

  .body {
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-card);
    background: var(--color-card);
  }

  .highlight {
    padding-block: var(--space-4);
    border-color: var(--color-accent-soft);
    background: var(--color-accent-soft);
  }
</style>
