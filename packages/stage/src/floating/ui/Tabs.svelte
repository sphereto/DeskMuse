<script lang="ts" generics="T extends string">
  let { tabs, current = $bindable(), label }: { tabs: readonly { id: T; label: string }[]; current: T; label: string } =
    $props();
</script>

<nav aria-label={label}>
  {#each tabs as t (t.id)}
    <button type="button" aria-current={current === t.id ? "page" : undefined} onclick={() => (current = t.id)}>
      {t.label}
    </button>
  {/each}
</nav>

<style>
  nav {
    display: flex;
    gap: var(--space-1);
    padding: var(--space-1);
    border-radius: var(--radius-card);
    background: var(--color-track);
  }

  button {
    flex: 1;
    height: var(--size-icon-button);
    border: 0;
    border-radius: var(--radius-segment);
    background: transparent;
    color: var(--color-muted);
    font-weight: var(--weight-medium);
  }

  button[aria-current="page"] {
    background: var(--color-card);
    color: var(--color-ink);
    font-weight: var(--weight-bold);
    box-shadow: var(--shadow-raised);
  }
</style>
