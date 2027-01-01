<script lang="ts">
  import { onMount, tick } from "svelte";
  import { describeAi, type Footer } from "../chatlog";
  import type { Bridge } from "./bridge";
  import { addMessage, makeId, markFailed, withEarlier, type Message } from "./messages";
  import Button from "./ui/Button.svelte";
  import Header from "./ui/Header.svelte";

  let { bridge }: { bridge: Bridge } = $props();

  let messages = $state.raw<Message[]>([]);
  let thinking = $state(false);
  let footer = $state<Footer | null>(null);
  let copied = $state("");
  let log: HTMLDivElement;
  let timer = 0;

  async function scrollDown(): Promise<void> {
    await tick();
    log.scrollTop = log.scrollHeight;
  }

  function add(from: Message["from"], text: string, id: string = makeId()): void {
    messages = addMessage(messages, { id, from, text, time: Date.now(), status: "sent" });
    void scrollDown();
  }

  async function copy(message: Message): Promise<void> {
    try {
      await navigator.clipboard.writeText(message.text);
      copied = message.id;
    } catch {
      copied = "";
    }
  }

  function think(on: boolean): void {
    window.clearTimeout(timer);
    thinking = on;
    if (on) timer = window.setTimeout(() => (thinking = false), 20_000);
  }

  async function refreshFooter(): Promise<void> {
    const view = await bridge.aiStatus();
    if (!view) return;
    const next = describeAi(view);
    // Said without naming a character, since the character can be changed.
    footer = {
      level: next.level,
      text:
        next.level === "off"
          ? "No AI connected. Replies are built in."
          : next.level === "stopped"
            ? "Monthly budget reached. Replies are built in."
            : next.level === "paused"
              ? "Daily limit reached. Replies are built in until tomorrow."
              : next.text,
    };
  }

  const timeOf = (ms: number): string =>
    ms === 0 ? "" : new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });

  onMount(() => {
    void (async () => {
      await bridge.on("ui-sent", ({ id, text }) => {
        add("user", text, id);
        think(true);
      });
      await bridge.on("you-said", ({ text }) => {
        add("user", text);
        think(true);
      });
      await bridge.on("said", ({ text }) => {
        think(false);
        add("assistant", text);
      });
      await bridge.on("written", ({ title, text }) => {
        messages = addMessage(messages, { id: makeId(), from: "assistant", title, text, time: Date.now(), status: "sent" });
        // From its beginning: it can be longer than the window.
        void tick().then(() => log.lastElementChild?.scrollIntoView({ block: "start" }));
      });
      await bridge.on("ui-failed", ({ id }) => {
        think(false);
        messages = markFailed(messages, id);
      });
      await bridge.on("ai-changed", () => void refreshFooter());
      void refreshFooter();
      messages = withEarlier(messages, await bridge.earlier());
      void scrollDown();
    })();
    return () => window.clearTimeout(timer);
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && bridge.hideHistory()} onfocus={() => !messages.at(-1)?.title && void scrollDown()} />

<main>
  <Header closeLabel="Hide history" onclose={() => bridge.hideHistory()}>
    <h1>History</h1>
  </Header>

  <div class="log" bind:this={log} role="log" aria-live="polite" aria-label="Conversation">
    {#each messages as m, i (m.id)}
      {#if m.status === "earlier" && i === 0}
        <div class="divider">Earlier</div>
      {:else if m.status !== "earlier" && (i === 0 || messages[i - 1]?.status === "earlier")}
        <div class="divider">{i === 0 ? "Today" : "Now"}</div>
      {/if}
      <div class={["message", m.from, { earlier: m.status === "earlier" }]}>
        <p>{#if m.title}<strong>{m.title}</strong>{/if}{m.text}</p>
        {#if m.status === "failed"}<small class="failed">Not sent</small>
        {:else if m.title}<Button kind="quiet" onclick={() => copy(m)}>{copied === m.id ? "Copied" : "Copy"}</Button>
        {:else if m.time && m.from === "assistant"}<small>{timeOf(m.time)}</small>{/if}
      </div>
    {:else}
      <p class="empty">Your conversation will appear here.</p>
    {/each}
    {#if thinking}
      <div class="message assistant"><p aria-label="Thinking">…</p></div>
    {/if}
  </div>

  {#if footer}
    <footer class={footer.level}>{footer.text}</footer>
  {/if}
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }

  h1 {
    margin: 0 0 0 var(--space-2);
    font-size: var(--text-xl);
    font-weight: var(--weight-title);
    letter-spacing: -0.01em;
  }

  .log {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-4);
  }

  /* A short conversation sits at the bottom, near the input bar. Unlike justify-content, this still scrolls. */
  .log > :first-child {
    margin-top: auto;
  }

  .message {
    align-self: flex-start;
    max-width: 82%;
  }

  .message.user {
    align-self: flex-end;
  }

  p {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-bubble) var(--radius-bubble) var(--radius-bubble) var(--radius-tail);
    background: var(--color-card);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  strong {
    display: block;
    margin-bottom: var(--space-1);
    font-weight: var(--weight-bold);
  }

  .user p {
    border-color: var(--color-accent-soft);
    border-radius: var(--radius-bubble) var(--radius-bubble) var(--radius-tail) var(--radius-bubble);
    background: var(--color-accent-soft);
  }

  .earlier p {
    color: var(--color-muted);
  }

  small {
    display: block;
    margin: var(--space-1) var(--space-1) 0;
    font-size: var(--text-xs);
    color: var(--color-muted);
  }

  .user small {
    text-align: right;
  }

  .failed {
    color: var(--color-danger);
  }

  .divider {
    text-align: center;
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
    color: var(--color-muted);
  }

  .empty {
    margin-block: auto;
    border: 0;
    background: transparent;
    color: var(--color-muted);
    text-align: center;
  }

  footer {
    padding: var(--space-3) var(--space-5);
    border-top: 1px solid var(--color-line);
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  footer.high,
  footer.stopped,
  footer.paused {
    color: var(--color-danger);
  }
</style>
