<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";

  /** On/off for a setting that applies at once. A real checkbox, drawn as a switch. */
  let { checked = $bindable(false), ...rest }: HTMLInputAttributes = $props();
</script>

<input {...rest} type="checkbox" role="switch" bind:checked />

<style>
  input {
    appearance: none;
    flex: none;
    position: relative;
    width: var(--size-control);
    height: calc(var(--space-5) + var(--space-1));
    margin: 0;
    border-radius: var(--radius-pill);
    background: var(--color-muted);
    cursor: pointer;
  }

  input::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: var(--size-icon);
    height: var(--size-icon);
    border-radius: var(--radius-pill);
    background: var(--color-card);
    transition: translate 0.15s;
  }

  input:checked {
    background: var(--color-accent);
  }

  input:checked::after {
    translate: var(--space-4) 0;
    background: var(--color-on-accent);
  }

  input:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
