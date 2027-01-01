<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";

  /** Ticking an item off a list. For settings use Switch. */
  let { checked = $bindable(false), ...rest }: HTMLInputAttributes = $props();
</script>

<input {...rest} type="checkbox" bind:checked />

<style>
  input {
    appearance: none;
    flex: none;
    display: grid;
    place-content: center;
    width: var(--space-5);
    height: var(--space-5);
    margin: 0;
    border: 1.5px solid var(--color-muted);
    border-radius: var(--radius-check);
    cursor: pointer;
  }

  input:checked {
    border-color: var(--color-accent);
    background: var(--color-accent);
  }

  input:checked::after {
    content: "";
    width: 5px;
    height: 9px;
    margin-top: -2px;
    border: solid var(--color-on-accent);
    border-width: 0 2px 2px 0;
    rotate: 45deg;
  }
</style>
