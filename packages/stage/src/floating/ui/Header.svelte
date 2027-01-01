<script lang="ts">
  import type { Snippet } from "svelte";
  import IconButton from "./IconButton.svelte";

  /** The top of every window: a title or tabs on the left, Close on the right. */
  let { closeLabel, onclose, children }: { closeLabel: string; onclose: () => void; children: Snippet } = $props();
</script>

<header>
  <div class="grow">{@render children()}</div>
  <IconButton icon="close" label={closeLabel} title="{closeLabel} (Esc)" onclick={onclose} />
</header>

<style>
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--size-header);
    padding: 0 var(--space-3);
    border-bottom: 1px solid var(--color-line);
    background: var(--color-card);
  }
</style>
