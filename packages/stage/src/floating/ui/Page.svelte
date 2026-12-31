<script lang="ts">
  import type { Snippet } from "svelte";

  /** The scrolling body of a panel page, with an optional bar of actions that stays at the bottom. */
  let { children, footer }: { children: Snippet; footer?: Snippet } = $props();
</script>

<div class="page">{@render children()}</div>
{#if footer}<footer>{@render footer()}</footer>{/if}

<style>
  .page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
  }

  /* Cards keep their height; the page scrolls. */
  .page > :global(*) {
    flex: none;
  }

  footer {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border-top: 1px solid var(--color-line);
    background: var(--color-card);
  }
</style>
