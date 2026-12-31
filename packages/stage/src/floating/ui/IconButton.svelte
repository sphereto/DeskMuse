<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  interface Props extends HTMLButtonAttributes {
    icon: IconName;
    label: string;
    /** Filled with the accent colour: the one action that is live right now. */
    active?: boolean;
    narrow?: boolean;
  }

  let { icon, label, active = false, narrow = false, title = label, type = "button", ...rest }: Props = $props();
</script>

<button {...rest} {type} {title} aria-label={label} class={{ active, narrow }}><Icon name={icon} /></button>

<style>
  button {
    flex: none;
    width: var(--size-icon-button);
    height: var(--size-icon-button);
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--color-muted);
  }

  button:hover {
    background: var(--color-track);
    color: var(--color-ink);
  }

  .narrow {
    width: calc(var(--space-5) + var(--space-1));
    cursor: grab;
  }

  .active,
  .active:hover {
    background: var(--color-accent);
    color: var(--color-on-accent);
  }
</style>
