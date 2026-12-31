<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends HTMLButtonAttributes {
    /** primary: the main action. secondary: any other. quiet: an action on a row. */
    kind?: "primary" | "secondary" | "quiet";
    tone?: "danger" | "accent" | undefined;
    grow?: boolean;
    children: Snippet;
  }

  let { kind = "secondary", tone, grow = false, type = "button", children, ...rest }: Props = $props();
</script>

<button {...rest} {type} class={[kind, tone, { grow }]}>{@render children()}</button>

<style>
  button {
    flex: none;
    height: var(--size-control);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-control);
    background: var(--color-card);
    font-weight: var(--weight-bold);
    white-space: nowrap;
  }

  .primary {
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }

  .quiet {
    height: var(--size-icon-button);
    padding: 0 var(--space-1);
    border: 0;
    background: transparent;
    color: var(--color-muted);
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
  }

  .danger {
    color: var(--color-danger);
  }

  .accent {
    color: var(--color-accent);
  }

  .grow {
    flex: 1;
  }
</style>
