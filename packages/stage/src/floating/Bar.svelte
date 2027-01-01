<script lang="ts">
  import { onMount } from "svelte";
  import { HoldToTalk } from "../talk";
  import type { Bridge, InputState } from "./bridge";
  import { makeId } from "./messages";
  import IconButton from "./ui/IconButton.svelte";

  let { bridge }: { bridge: Bridge } = $props();

  const THINKING_GIVE_UP_MS = 20_000;
  const RECORDING_LIMIT_MS = 30_000;

  let draft = $state("");
  let mode = $state<InputState>("idle");
  let problem = $state("");
  let input: HTMLInputElement;
  let timer = 0;
  let limit = 0;

  function setMode(next: InputState, message = ""): void {
    window.clearTimeout(timer);
    mode = next;
    problem = message;
    if (next === "thinking") timer = window.setTimeout(() => setMode("idle"), THINKING_GIVE_UP_MS);
    if (next === "error") timer = window.setTimeout(() => setMode("idle"), 8000);
    bridge.emit("ui-state", { state: next });
  }

  async function sendText(raw: string): Promise<void> {
    const text = raw.trim();
    if (text === "") return;
    const id = makeId();
    bridge.emit("ui-sent", { id, text });
    setMode("thinking");
    try {
      await bridge.send(text);
    } catch (error) {
      bridge.emit("ui-failed", { id });
      setMode("error", `Could not send: ${String(error)}`);
    }
  }

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    const text = draft;
    draft = "";
    void sendText(text);
  }

  const talk = new HoldToTalk({
    start: () => bridge.listenStart(),
    stop: () => bridge.listenStop(),
    heard: (text) => void sendText(text),
    failed: (error) => setMode("error", String(error)),
  });

  function press(): void {
    if (mode === "listening") return;
    setMode("listening");
    talk.press();
    window.clearTimeout(limit);
    limit = window.setTimeout(release, RECORDING_LIMIT_MS);
  }

  function release(): void {
    if (mode !== "listening") return;
    window.clearTimeout(limit);
    setMode("idle");
    void talk.release();
  }

  const isTalkKey = (key: string): boolean => key === " " || key === "Enter";

  function micDown(event: PointerEvent): void {
    if (event.button !== 0) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    press();
  }

  function micKeyDown(event: KeyboardEvent): void {
    if (!isTalkKey(event.key)) return;
    event.preventDefault();
    if (!event.repeat) press();
  }

  function shortcuts(event: KeyboardEvent): void {
    if (event.ctrlKey && event.key.toLowerCase() === "h") {
      event.preventDefault();
      bridge.toggleHistory();
    } else if (event.key === "Escape") {
      bridge.hideHistory();
    }
  }

  onMount(() => {
    void bridge.setUpWindow();
    void bridge.on("said", () => {
      if (mode === "thinking") setMode("idle");
    });
    void bridge.on("ui-mic", () => (mode === "listening" ? release() : press()));
    input.focus();
    return () => {
      window.clearTimeout(timer);
      window.clearTimeout(limit);
    };
  });
</script>

<svelte:window onkeydown={shortcuts} onblur={release} onfocus={() => input.focus()} />

<form class="bar" data-state={mode} onsubmit={submit}>
  <IconButton icon="grip" narrow label="Move the input bar" title="Drag to move" onpointerdown={(e) => e.button === 0 && bridge.startDrag()} />

  <input
    bind:this={input}
    bind:value={draft}
    type="text"
    maxlength="400"
    autocomplete="off"
    aria-label="Message"
    aria-describedby="status"
    placeholder={mode === "listening" ? "Listening…" : mode === "thinking" ? "Thinking…" : "Say something…"}
  />

  <span id="status" class="status" role="status" title={problem}>
    {#if mode === "error"}Not sent<span class="hidden">: {problem}</span>
    {:else if mode === "thinking"}<i></i><i></i><i></i><span class="hidden">Thinking</span>{/if}
  </span>

  <IconButton
    icon="mic"
    label="Hold to talk"
    active={mode === "listening"}
    aria-pressed={mode === "listening"}
    onpointerdown={micDown}
    onpointerup={release}
    onpointercancel={release}
    onlostpointercapture={release}
    onblur={release}
    onkeydown={micKeyDown}
    onkeyup={(e) => isTalkKey(e.key) && release()}
  />

  {#if draft.trim() !== ""}
    <IconButton icon="send" type="submit" label="Send" active />
  {:else}
    <IconButton icon="history" label="Show or hide history" title="History (Ctrl+H)" onclick={() => bridge.toggleHistory()} />
  {/if}
</form>

<style>
  /* This window is see-through. The selector outranks the background set in base.css, whatever order they load in. */
  :global(html:root),
  :global(html:root body) {
    background: transparent;
    overflow: hidden;
  }

  .bar {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    height: var(--size-bar);
    margin: 10px var(--space-5);
    padding: 0 var(--space-2);
    background: var(--color-card);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-pill);
    box-shadow: var(--shadow-bar);
    opacity: 0.72;
    transition: opacity 0.2s;
  }

  .bar:hover,
  .bar:focus-within,
  .bar:not([data-state="idle"]) {
    opacity: 1;
  }

  .bar:focus-within,
  .bar[data-state="listening"] {
    border-color: var(--color-accent);
  }

  input {
    flex: 1;
    min-width: 0;
    height: var(--size-icon-button);
    padding: 0 var(--space-1);
    border: 0;
    background: transparent;
  }

  input:focus-visible {
    outline: none;
  }

  input::placeholder {
    color: var(--color-muted);
  }

  .status {
    display: flex;
    gap: var(--space-1);
    white-space: nowrap;
    color: var(--color-danger);
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
  }

  i {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-pill);
    background: var(--color-accent);
    animation: blink 1s infinite alternate;
  }

  i:nth-child(2) {
    animation-delay: 0.2s;
  }

  i:nth-child(3) {
    animation-delay: 0.4s;
  }

  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  @keyframes blink {
    from {
      opacity: 0.25;
    }
  }
</style>
