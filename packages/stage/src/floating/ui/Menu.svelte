<script lang="ts" module>
  export interface MenuItem {
    label: string;
    onselect: () => void;
    /** Takes something away. Shown in red, last, under a line. */
    danger?: boolean;
    /** For what cannot be undone: the first click only changes the words to these. */
    confirm?: string;
  }
</script>

<script lang="ts">
  import IconButton from "./IconButton.svelte";

  interface Props {
    /** What the actions are for: "Actions for Tea". */
    label: string;
    items: MenuItem[];
    /** For under a message, where there is little room. */
    small?: boolean;
    /** Tells when an item waits for its second click. */
    onarm?: (armed: boolean) => void;
  }

  let { label, items, small = false, onarm }: Props = $props();

  const id = $props.id();
  /** A double click must not count as being sure. */
  const SURE_AFTER_MS = 400;

  let open = $state(false);
  let armed = $state<string | null>(null);
  let armedAt = 0;
  /** Opened from the keyboard, so the first item takes the focus. */
  let enter = false;
  let root: HTMLElement;
  let list: HTMLDivElement;

  // Dangerous ones go last, whatever order they were given in.
  const sorted = $derived([...items].sort((a, b) => Number(!!a.danger) - Number(!!b.danger)));

  const trigger = (): HTMLButtonElement => root.querySelector("button")!;
  const entries = (): HTMLButtonElement[] => [...list.querySelectorAll("button")];

  function arm(item: string | null): void {
    if (armed === item) return;
    armed = item;
    armedAt = performance.now();
    onarm?.(item !== null);
  }

  function toggled(event: ToggleEvent): void {
    open = event.newState === "open";
    if (!open) arm(null);
    else if (enter) entries()[0]?.focus();
    enter = false;
  }

  function close(): void {
    trigger().focus();
    list.hidePopover();
  }

  function select(item: MenuItem): void {
    if (item.confirm && armed !== item.label) {
      arm(item.label);
      return;
    }
    if (item.confirm && performance.now() - armedAt < SURE_AFTER_MS) return;
    close();
    item.onselect();
  }

  function keys(event: KeyboardEvent): void {
    if (!open) {
      if (event.key !== "ArrowDown") return;
      event.preventDefault();
      // A click that no pointer made opens it as the keyboard does.
      trigger().click();
      return;
    }
    const all = entries();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const go: Record<string, number> = {
      ArrowDown: (at + 1) % all.length,
      ArrowUp: at <= 0 ? all.length - 1 : at - 1,
      Home: 0,
      End: all.length - 1,
    };
    if (event.key in go) all[go[event.key]!]?.focus();
    else if (event.key === "Escape") close();
    else {
      // Tab goes on from the button, as if the menu had not been there.
      if (event.key === "Tab") close();
      return;
    }
    event.preventDefault();
    // Escape closes the menu, not the window around it.
    event.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<span class={["menu", { open }]} bind:this={root} onkeydown={keys}>
  <IconButton
    icon="dots"
    {label}
    {small}
    title="More"
    aria-haspopup="menu"
    aria-expanded={open}
    commandfor={id}
    command="toggle-popover"
    onclick={(e) => (enter = e.detail === 0)}
  />
  <div {id} class="list" popover="auto" role="menu" aria-label={label} bind:this={list} onbeforetoggle={(e) => (open = e.newState === "open")} ontoggle={toggled}>
    {#if open}
      {#each sorted as item, i (item.label)}
        {#if item.danger && i > 0 && !sorted[i - 1]!.danger}<hr aria-hidden="true" />{/if}
        <button type="button" role="menuitem" tabindex="-1" class={{ danger: item.danger }} onpointermove={(e) => e.currentTarget.focus()} onclick={() => select(item)}>
          <span aria-live="polite">{armed === item.label ? item.confirm : item.label}</span>
        </button>
      {/each}
    {/if}
  </div>
</span>

<style>
  .menu {
    flex: none;
    display: inline-flex;
  }

  .list {
    /* Under the button, its right edges in line. It flips where there is no room. */
    position-area: block-end span-inline-start;
    position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
    inset: auto;
    min-width: 168px;
    margin: var(--space-1) 0;
    padding: var(--space-1);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-card);
    background: var(--color-card);
    color: var(--color-ink);
    box-shadow: var(--shadow-bar);
  }

  .list button {
    display: block;
    width: 100%;
    height: var(--size-icon-button);
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-segment);
    background: transparent;
    font-weight: var(--weight-medium);
    text-align: left;
    white-space: nowrap;
  }

  .list button:focus {
    background: var(--color-track);
  }

  .list button:focus-visible {
    outline-offset: -2px;
  }

  .list .danger {
    color: var(--color-danger);
  }

  .list .danger:focus {
    background: var(--color-danger-soft);
  }

  hr {
    margin: var(--space-1) var(--space-2);
    border: 0;
    border-top: 1px solid var(--color-line);
  }

  @media (prefers-reduced-motion: no-preference) {
    .list:popover-open {
      transition:
        opacity 0.1s,
        translate 0.1s;

      @starting-style {
        opacity: 0;
        translate: 0 calc(-1 * var(--space-1));
      }
    }
  }
</style>
