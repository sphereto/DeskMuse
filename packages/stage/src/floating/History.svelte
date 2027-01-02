<script lang="ts">
  import { onMount, tick } from "svelte";
  import { describeAi, type Footer } from "../chatlog";
  import type { Bridge } from "./bridge";
  import {
    addMessage,
    dayName,
    forgetOp,
    fromTurns,
    makeId,
    marked,
    matching,
    sameDay,
    setStatus,
    type HistoryOp,
    type HistoryPage,
    type Message,
  } from "./messages";
  import Button from "./ui/Button.svelte";
  import Header from "./ui/Header.svelte";
  import IconButton from "./ui/IconButton.svelte";

  let { bridge }: { bridge: Bridge } = $props();

  /** What was said before this page opened is read from her memory; the rest is heard as it happens. */
  const openedAt = Date.now();
  let session = $state.raw<Message[]>([]);
  let saved = $state.raw<Message[]>([]);
  let found = $state.raw<Message[]>([]);
  let moreSaved = $state(false);
  let moreFound = $state(false);

  let searching = $state(false);
  let find = $state("");
  let thinking = $state(false);
  let footer = $state<Footer | null>(null);
  let problem = $state("");
  let copied = $state("");
  /** The exchange that the next click deletes, or "all". */
  let sure = $state("");
  /** Something was said while the user was reading further up. */
  let below = $state(false);
  let log: HTMLDivElement;
  let searchBox = $state<HTMLInputElement>();
  let thinkTimer = 0;
  let sureTimer = 0;
  let copyTimer = 0;
  let findTimer = 0;
  let asked = 0;

  const looking = $derived(searching && find.trim() !== "");
  const shown = $derived(looking ? [...found, ...matching(session, find)] : [...saved, ...session]);
  const more = $derived(looking ? moreFound : moreSaved);

  const atEnd = (): boolean => log.scrollHeight - log.scrollTop - log.clientHeight < 60;

  async function scrollDown(): Promise<void> {
    await tick();
    log.scrollTop = log.scrollHeight;
    below = false;
  }

  function add(message: Omit<Message, "exchange" | "time" | "status">): void {
    const follow = atEnd() || message.from === "user";
    session = addMessage(session, { ...message, time: Date.now(), status: "sent" });
    if (looking) return;
    if (!follow) below = true;
    // A longer text is shown from its beginning: it can be longer than the window.
    else if (message.title) void tick().then(() => log.querySelector(".message:last-of-type")?.scrollIntoView({ block: "start" }));
    else void scrollDown();
  }

  function think(on: boolean): void {
    window.clearTimeout(thinkTimer);
    thinking = on;
    if (on) thinkTimer = window.setTimeout(() => (thinking = false), 20_000);
  }

  async function ask(op: HistoryOp): Promise<HistoryPage | null> {
    problem = "";
    try {
      return await bridge.history(op);
    } catch (error) {
      problem = `That did not work: ${String(error)}`;
      return null;
    }
  }

  async function readSaved(): Promise<void> {
    const page = await ask({ type: "read", beforeMs: openedAt, words: "" });
    if (!page) return;
    saved = fromTurns(page.turns);
    moreSaved = page.more;
  }

  async function readMore(): Promise<void> {
    const list = looking ? found : saved;
    const page = await ask({ type: "read", beforeMs: list[0]?.time ?? openedAt, words: looking ? find : "" });
    if (!page) return;
    const height = log.scrollHeight;
    const top = log.scrollTop;
    const older = fromTurns(page.turns);
    if (looking) [found, moreFound] = [[...older, ...found], page.more];
    else [saved, moreSaved] = [[...older, ...saved], page.more];
    // What was being read stays where it is.
    await tick();
    log.scrollTop = top + log.scrollHeight - height;
  }

  async function search(): Promise<void> {
    const turn = ++asked;
    if (!looking) return;
    const page = await ask({ type: "read", beforeMs: openedAt, words: find });
    // Something else was typed meanwhile.
    if (!page || turn !== asked) return;
    found = fromTurns(page.turns);
    moreFound = page.more;
    void scrollDown();
  }

  function typed(): void {
    window.clearTimeout(findTimer);
    findTimer = window.setTimeout(() => void search(), 150);
  }

  async function openSearch(): Promise<void> {
    searching = true;
    await tick();
    searchBox?.select();
  }

  function closeSearch(): void {
    searching = false;
    find = "";
    found = [];
    asked++;
    void scrollDown();
  }

  async function copy(message: Message): Promise<void> {
    try {
      await navigator.clipboard.writeText(message.text);
      copied = message.id;
      window.clearTimeout(copyTimer);
      copyTimer = window.setTimeout(() => (copied = ""), 2000);
    } catch {
      problem = "The text could not be copied.";
    }
  }

  /** Deleting takes two clicks, because it cannot be undone. True on the second. */
  function confirmed(what: string): boolean {
    window.clearTimeout(sureTimer);
    if (sure === what) {
      sure = "";
      return true;
    }
    sure = what;
    sureTimer = window.setTimeout(() => (sure = ""), 4000);
    return false;
  }

  async function remove(exchange: string): Promise<void> {
    if (!confirmed(exchange)) return;
    const op = forgetOp(exchange.startsWith("saved-") ? shown : session, exchange);
    if (op && !(await ask(op))) return;
    const rest = (list: Message[]): Message[] => list.filter((m) => m.exchange !== exchange);
    [session, saved, found] = [rest(session), rest(saved), rest(found)];
  }

  async function clearAll(): Promise<void> {
    if (confirmed("all") && (await ask({ type: "clear" }))) empty();
  }

  function empty(): void {
    session = saved = found = [];
    moreSaved = moreFound = below = false;
    think(false);
  }

  async function again(message: Message): Promise<void> {
    session = setStatus(session, message.id, "sent");
    think(true);
    try {
      await bridge.send(message.text);
    } catch {
      think(false);
      session = setStatus(session, message.id, "failed");
    }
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

  function keys(event: KeyboardEvent): void {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
      event.preventDefault();
      void openSearch();
    } else if (event.key === "Escape") {
      if (searching) closeSearch();
      else bridge.hideHistory();
    }
  }

  const timeOf = (ms: number): string => new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });

  onMount(() => {
    void (async () => {
      await bridge.on("ui-sent", ({ id, text }) => {
        add({ id, from: "user", text });
        think(true);
      });
      await bridge.on("you-said", ({ text }) => {
        add({ id: makeId(), from: "user", text });
        think(true);
      });
      await bridge.on("said", ({ text }) => {
        think(false);
        add({ id: makeId(), from: "assistant", text });
      });
      await bridge.on("written", ({ title, text }) => add({ id: makeId(), from: "assistant", title, text }));
      await bridge.on("ui-failed", ({ id }) => {
        think(false);
        session = setStatus(session, id, "failed");
      });
      await bridge.on("ai-changed", () => void refreshFooter());
      await bridge.on("history-cleared", empty);
      await bridge.on("history-changed", () => void readSaved());
      void refreshFooter();
      await readSaved();
      void scrollDown();
    })();
    return () => [thinkTimer, sureTimer, copyTimer, findTimer].forEach((t) => window.clearTimeout(t));
  });
</script>

<svelte:window onkeydown={keys} />

<main>
  <Header closeLabel="Hide history" onclose={() => bridge.hideHistory()}>
    <div class="line">
      <h1 class="grow">History</h1>
      <IconButton icon="search" label="Search" title="Search (Ctrl+F)" aria-expanded={searching} onclick={() => (searching ? closeSearch() : openSearch())} />
    </div>
  </Header>

  {#if searching}
    <div class="find" role="search">
      <input class="field" type="text" bind:this={searchBox} bind:value={find} oninput={typed} placeholder="Search everything you said…" aria-label="Search the conversation" maxlength="100" autocomplete="off" />
    </div>
  {/if}

  <div class="log" bind:this={log} onscroll={() => below && atEnd() && (below = false)} role="log" aria-live="polite" aria-label="Conversation">
    {#if more}
      <div class="older"><Button kind="quiet" tone="accent" onclick={readMore}>{looking ? "Show older matches" : "Show older messages"}</Button></div>
    {/if}
    {#each shown as m, i (m.id)}
      {#if i === 0 || !sameDay(shown[i - 1]!.time, m.time)}
        <div class="divider">{dayName(m.time, Date.now())}</div>
      {/if}
      <div class={["message", m.from, { doomed: sure === m.exchange }]}>
        <p>{#if m.title}<strong>{m.title}</strong>{/if}{#each marked(m.text, looking ? find : "") as part}{#if part.hit}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}</p>
        <div class="under">
          {#if m.status === "failed"}
            <small class="failed">Not sent</small>
            <Button kind="quiet" tone="accent" onclick={() => again(m)}>Try again</Button>
          {:else}
            <small>{timeOf(m.time)}</small>
          {/if}
          <span class={["actions", { kept: copied === m.id || sure === m.exchange }]}>
            <Button kind="quiet" onclick={() => copy(m)}>{copied === m.id ? "Copied" : "Copy"}</Button>
            <Button kind="quiet" tone={sure === m.exchange ? "danger" : undefined} onclick={() => remove(m.exchange)}>{sure !== m.exchange ? "Delete" : shown.filter((x) => x.exchange === m.exchange).length > 1 ? "Delete both?" : "Sure?"}</Button>
          </span>
        </div>
      </div>
    {:else}
      <p class="empty">{looking ? `Nothing found for “${find.trim()}”.` : "Your conversation will appear here."}</p>
    {/each}
    {#if thinking && !looking}
      <div class="message assistant"><p aria-label="Thinking">…</p></div>
    {/if}
  </div>

  {#if below && !looking}
    <div class="jump"><Button kind="primary" onclick={scrollDown}>New message</Button></div>
  {/if}

  {#if problem || footer || shown.length > 0}
    <footer class={problem ? "high" : footer?.level}>
      <span class="grow" role="status">{problem || footer?.text}</span>
      {#if shown.length > 0 && !looking}
        <Button kind="quiet" tone={sure === "all" ? "danger" : undefined} onclick={clearAll}>{sure === "all" ? "Delete all of it?" : "Clear"}</Button>
      {/if}
    </footer>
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
    width: fit-content;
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
    margin-left: auto;
    border-color: var(--color-accent-soft);
    border-radius: var(--radius-bubble) var(--radius-bubble) var(--radius-tail) var(--radius-bubble);
    background: var(--color-accent-soft);
  }

  .doomed p {
    border-color: var(--color-danger);
  }

  mark {
    border-radius: var(--radius-tail);
    background: var(--color-accent);
    /* A little wider than its letters, without moving the ones around it. */
    box-shadow: 0 0 0 2px var(--color-accent);
    color: var(--color-on-accent);
  }

  .find {
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid var(--color-line);
    background: var(--color-card);
  }

  .older {
    align-self: center;
  }

  .under {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--space-5);
    padding-inline: var(--space-1);
  }

  /* Mirrored, so the time stays under the bubble's edge while the buttons are hidden. */
  .user .under {
    flex-direction: row-reverse;
  }

  .under :global(button) {
    height: var(--space-5);
  }

  /* Out of the way until the message is pointed at, or reached with the keyboard. */
  .actions {
    display: flex;
    gap: var(--space-1);
    opacity: 0;
  }

  .message:hover .actions,
  .message:focus-within .actions,
  .actions.kept {
    opacity: 1;
  }

  .jump {
    display: flex;
    justify-content: center;
    height: 0;
  }

  .jump > :global(button) {
    transform: translateY(calc(-100% - var(--space-2)));
    box-shadow: var(--shadow-bar);
  }

  small {
    font-size: var(--text-xs);
    color: var(--color-muted);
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
    width: auto;
    margin-block: auto;
    border: 0;
    background: transparent;
    color: var(--color-muted);
    text-align: center;
  }

  footer {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: calc(var(--size-icon-button) + var(--space-2));
    padding: 0 var(--space-5);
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
