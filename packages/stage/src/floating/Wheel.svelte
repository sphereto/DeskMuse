<script lang="ts">
  // Right-click on the character. Click a button, or hold the right button, flick towards one and let go.
  import { onMount, tick } from "svelte";
  import Icon from "./ui/Icon.svelte";
  import { flicked, items, loadStyle, offset, OUTER, place, wedge, type Host, type Ring, type Style } from "./wheel";

  let { host }: { host: Host } = $props();

  /** Holding the flick on More this long opens its ring. */
  const DWELL_MS = 300;
  /** A safety net: a forgotten wheel must not keep the screen from being clicked. */
  const IDLE_MS = 15_000;

  let open = $state(false);
  let style = $state<Style>("ring");
  let ring = $state<Ring>("first");
  let centre = $state<{ x: number; y: number; side: 1 | -1 }>({ x: 0, y: 0, side: 1 });
  let hover = $state(-1);
  let muted = $state(false);
  let listening = $state(false);
  let quitArmed = $state(false);
  let buttons = $state<HTMLButtonElement[]>([]);
  /** Where the right button went down, while it is still down. */
  let press: { x: number; y: number } | null = null;
  let dwell = 0;
  let idle = 0;

  const list = $derived(
    items(style, ring, { listening, muted, quitArmed }).map((item, i, all) => ({
      ...item,
      at: offset(style, i, all.length, centre.side),
      path: style === "ring" ? wedge(i, all.length) : "",
    })),
  );

  function show(x: number, y: number): void {
    style = loadStyle();
    centre = place(style, x, y, window.innerWidth, window.innerHeight);
    open = true;
    switchTo("first");
    stayOpen();
    void host.setOpen(true).then((value) => (muted = value));
  }

  async function close(): Promise<void> {
    if (!open) return;
    open = false;
    press = null;
    window.clearTimeout(dwell);
    window.clearTimeout(idle);
    await host.setOpen(false);
  }

  function stayOpen(): void {
    window.clearTimeout(idle);
    idle = window.setTimeout(() => void close(), IDLE_MS);
  }

  function switchTo(next: Ring): void {
    ring = next;
    hover = -1;
    quitArmed = false;
  }

  async function choose(index: number): Promise<void> {
    const item = list[index];
    if (!item) return;
    stayOpen();
    if (item.id === "more") {
      switchTo("more");
    } else if (item.id === "quit" && !quitArmed) {
      quitArmed = true;
      hover = index;
    } else {
      // Closed first, so the window the action opens is left with the keyboard.
      await close();
      host.run(item.id);
    }
  }

  function point(index: number): void {
    if (index === hover) return;
    hover = index;
    if (list[index]?.id !== "quit") quitArmed = false;
    window.clearTimeout(dwell);
    if (press && list[index]?.id === "more") dwell = window.setTimeout(() => switchTo("more"), DWELL_MS);
  }

  /** The button under the pointer, or else the one the held press was flicked towards. */
  function aimed(event: PointerEvent): number {
    const under = (event.target as Element | null)?.closest?.("[data-index]");
    if (under) return Number(under.getAttribute("data-index"));
    return press ? flicked(style, event.clientX - press.x, event.clientY - press.y, list.length) : -1;
  }

  function down(event: PointerEvent): void {
    if (event.button !== 2) return;
    event.preventDefault();
    press = { x: event.clientX, y: event.clientY };
    show(event.clientX, event.clientY);
  }

  function move(event: PointerEvent): void {
    if (!open) return;
    stayOpen();
    // The release can be lost outside the window.
    if (press && (event.buttons & 2) === 0) press = null;
    point(aimed(event));
  }

  function up(event: PointerEvent): void {
    if (!open || event.button !== 2 || !press) return;
    const index = aimed(event);
    press = null;
    window.clearTimeout(dwell);
    if (index >= 0) void choose(index);
  }

  function centreButton(): void {
    if (ring === "more") switchTo("first");
    else void close();
  }

  async function keys(event: KeyboardEvent): Promise<void> {
    if (!open) return;
    stayOpen();
    if (event.key === "Escape") {
      void close();
      return;
    }
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const next = at < 0 ? 0 : (at + step + list.length) % list.length;
    await tick();
    buttons[next]?.focus();
  }

  onMount(() => {
    host.on("ui-state", ({ state }) => (listening = state === "listening"));
    host.on("visibility", ({ visible }) => {
      if (!visible) void close();
    });
  });
</script>

<svelte:window
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onkeydown={keys}
  onblur={() => void close()}
  oncontextmenu={(e) => e.preventDefault()}
/>

{#if open}
  <!-- Covers the whole window, so a click elsewhere closes the wheel and never reaches the character. -->
  <div class="cover" role="presentation" onpointerdown={(e) => e.button === 0 && e.target === e.currentTarget && void close()}>
    <div class={["wheel", style, { leftwards: centre.side === -1 }]} role="menu" aria-label="Character menu" style:left="{centre.x}px" style:top="{centre.y}px">
      {#if style === "halo"}
        <svg class="band" viewBox="-130 -130 260 160" aria-hidden="true"><path d="M-96 0A96 96 0 0 1 96 0" /></svg>
      {/if}
      <div class="items">
        {#key ring}
          {#each list as item, i (item.id)}
            <button
              bind:this={buttons[i]}
              type="button"
              class={["item", `item-${item.id}`, { on: item.on, aimed: hover === i, armed: quitArmed && item.id === "quit" }]}
              role={item.on === undefined ? "menuitem" : "menuitemcheckbox"}
              aria-checked={item.on}
              aria-label={item.name}
              data-index={i}
              style:--x="{item.at.x}px"
              style:--y="{item.at.y}px"
              style:--size="{OUTER * 2}px"
              style:clip-path={item.path ? `path('${item.path}')` : null}
              onfocus={() => point(i)}
              onclick={() => void choose(i)}
              ><span class="face"><Icon name={item.icon} />{#if style !== "halo"}<span class="text">{style === "ring" ? (item.short ?? item.name) : item.name}</span>{/if}</span></button
            >
          {/each}
        {/key}
      </div>
      {#if style === "ring"}
        <svg class="edges" viewBox="0 0 {OUTER * 2} {OUTER * 2}" width={OUTER * 2} height={OUTER * 2} aria-hidden="true">
          {#each list as item (item.id)}<path d={item.path} />{/each}
        </svg>
      {/if}
      {#if style !== "card"}
        <button type="button" class="centre" aria-label={ring === "more" ? "Back" : "Close"} onclick={centreButton}>
          <Icon name={ring === "more" ? "back" : "close"} />
        </button>
      {/if}
      {#if style === "halo" && list[hover]}<span class="name" aria-hidden="true">{list[hover]?.name}</span>{/if}
    </div>
  </div>
{/if}

<style>
  .cover {
    position: fixed;
    inset: 0;
    z-index: 1;
    font-family: var(--font);
    user-select: none;
  }

  .wheel {
    position: absolute;
    width: 0;
    height: 0;
  }

  button {
    position: absolute;
    padding: 0;
    border: 1px solid var(--color-line);
    background: var(--color-card);
    color: var(--color-ink);
    font: inherit;
    cursor: pointer;
  }

  button:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 2px;
  }

  .face {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
  }

  .text {
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
    white-space: nowrap;
  }

  .item.on {
    background: var(--color-accent-soft);
    color: var(--color-accent);
  }

  .item.aimed,
  .item:hover {
    background: var(--color-accent);
    color: var(--color-on-accent);
  }

  .item.armed {
    background: var(--color-danger);
    color: var(--color-on-accent);
  }

  /* Frosted ring: each button is the whole ring's box, cut down to its own slice. */
  .ring .item {
    left: calc(var(--size) / -2);
    top: calc(var(--size) / -2);
    width: var(--size);
    height: var(--size);
    border: 0;
    background: color-mix(in srgb, var(--color-card) 50%, transparent);
    backdrop-filter: blur(12px) saturate(1.4);
    -webkit-backdrop-filter: blur(12px) saturate(1.4);
    animation: appear 0.15s ease-out;
  }

  .ring .item.on {
    background: color-mix(in srgb, var(--color-accent-soft) 75%, transparent);
  }

  .ring .item.aimed,
  .ring .item:hover,
  .ring .item:focus-visible {
    background: color-mix(in srgb, var(--color-accent) 78%, transparent);
    color: var(--color-on-accent);
  }

  .ring .item.armed {
    background: color-mix(in srgb, var(--color-danger) 85%, transparent);
    color: var(--color-on-accent);
  }

  .ring .face {
    position: absolute;
    left: calc(50% + var(--x));
    top: calc(50% + var(--y));
    transform: translate(-50%, -50%);
    flex-direction: column;
    gap: var(--space-1);
  }

  .edges {
    position: absolute;
    left: -128px;
    top: -128px;
    fill: none;
    stroke: color-mix(in srgb, var(--color-card) 85%, transparent);
    pointer-events: none;
  }

  /* Side arc: labelled pills. */
  .arc .item {
    left: -64px;
    top: -20px;
    width: 128px;
    height: 40px;
    transform: translate(var(--x), var(--y));
    border-radius: var(--radius-pill);
    box-shadow: var(--shadow-bar);
    animation: fan 0.15s ease-out;
  }

  .arc .face {
    justify-content: flex-start;
    padding-inline: var(--space-4);
  }

  /* Halo: icons on a band above the pointer. */
  .band {
    position: absolute;
    left: -130px;
    top: -130px;
    width: 260px;
    height: 160px;
    overflow: visible;
    fill: none;
    stroke: var(--color-card);
    stroke-width: 50;
    stroke-linecap: round;
    pointer-events: none;
    filter: drop-shadow(0 6px 12px color-mix(in srgb, var(--color-ink) 18%, transparent));
  }

  .halo .item {
    left: -20px;
    top: -20px;
    width: 40px;
    height: 40px;
    transform: translate(var(--x), var(--y));
    border: 0;
    border-radius: var(--radius-pill);
    animation: fan 0.15s ease-out;
  }

  .halo .item:not(.on, .aimed, .armed, :hover) {
    background: transparent;
  }

  /* Compact card: a grid, with Hide and Quit along the bottom. */
  .card .items {
    position: absolute;
    left: 24px;
    top: 0;
    transform: translateY(-50%);
    display: grid;
    grid-template-columns: repeat(6, 34px);
    gap: var(--space-1);
    padding: var(--space-2);
    background: var(--color-card);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-card);
    box-shadow: var(--shadow-bar);
    animation: appear 0.15s ease-out;
  }

  .card.leftwards .items {
    left: auto;
    right: 24px;
  }

  .card .item {
    position: static;
    grid-column: span 2;
    min-width: 0;
    height: 58px;
    border-color: transparent;
    border-radius: var(--radius-control);
  }

  .card .face {
    flex-direction: column;
    gap: var(--space-1);
  }

  .card .item-toggle,
  .card .item-quit {
    grid-column: span 3;
    height: var(--size-control);
  }

  .card .item-toggle .face,
  .card .item-quit .face {
    flex-direction: row;
  }

  .centre {
    display: grid;
    place-items: center;
    width: var(--size-icon-button);
    height: var(--size-icon-button);
    left: calc(var(--size-icon-button) / -2);
    top: calc(var(--size-icon-button) / -2);
    border-radius: var(--radius-pill);
    color: var(--color-muted);
    box-shadow: var(--shadow-bar);
  }

  .name {
    position: absolute;
    top: -158px;
    transform: translateX(-50%);
    padding: var(--space-1) var(--space-2);
    background: var(--color-ink);
    border-radius: var(--radius-pill);
    color: var(--color-paper);
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
    white-space: nowrap;
    pointer-events: none;
  }

  @keyframes fan {
    from {
      opacity: 0;
      transform: translate(0, 0) scale(0.5);
    }
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .item,
    .card .items {
      animation: none;
    }
  }
</style>
