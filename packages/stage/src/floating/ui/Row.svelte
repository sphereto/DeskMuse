<script lang="ts">
  import type { Snippet } from "svelte";

  /** One line in a card. Rows after the first get a divider. */
  let { tall = false, children }: { tall?: boolean; children: Snippet } = $props();
</script>

<div class={["row", { tall }]}>{@render children()}</div>

<style>
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: var(--size-row);
    padding-block: var(--space-1);
  }

  .row + :global(*) {
    border-top: 1px solid var(--color-line);
  }

  .tall {
    min-height: var(--size-row-tall);
  }
</style>
