<script lang="ts">
  import type { Snippet } from "svelte";

  /** A group of related rows. `highlight` is for the one thing that needs attention now; `actions` is a menu for the whole card. */
  let { title = "", highlight = false, actions, children }: { title?: string; highlight?: boolean; actions?: Snippet | undefined; children: Snippet } = $props();
</script>

<section>
  {#if title}<div class="top"><h2>{title}</h2>{@render actions?.()}</div>{/if}
  <div class={["body", { highlight }]}>{@render children()}</div>
</section>

<style>
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: calc(var(--space-5) + var(--space-1));
    padding-inline: var(--space-1);
  }

  h2 {
    margin: 0;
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
