<script lang="ts">
  import { onMount, tick } from "svelte";
  import { boxTime, choiceFrom, countdown, dueSoon, plansWhen, repeatFrom, timerName, type PlansView, type ReminderView } from "../plansview";
  import type { PanelBridge } from "./panelBridge";
  import Button from "./ui/Button.svelte";
  import Card from "./ui/Card.svelte";
  import Checkbox from "./ui/Checkbox.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Menu from "./ui/Menu.svelte";
  import Page from "./ui/Page.svelte";
  import Row from "./ui/Row.svelte";

  let { bridge }: { bridge: PanelBridge } = $props();

  let view = $state.raw<PlansView | null>(null);
  let message = $state("");
  let remindText = $state("");
  let remindAt = $state(dueSoon(new Date()));
  let repeat = $state("once");
  let todoText = $state("");
  let noteText = $state("");
  let timerText = $state("");
  let timerMinutes = $state(10);
  let now = $state(Date.now());

  /** The one thing being changed, as it is in its boxes. `at` is empty for a to-do or a note. */
  let editing = $state<{ id: number; text: string; at: string; choice: string } | null>(null);
  /** What that reminder was before, to tell which parts were touched. */
  let before = { at: "", choice: "" };
  /** Shown for a while after something was removed. */
  let undo = $state("");
  let undoTimer = 0;

  const ringing = $derived(view?.reminders.filter((r) => r.ringing) ?? []);
  const waiting = $derived(view?.reminders.filter((r) => !r.ringing && r.kind !== "timer") ?? []);
  const timers = $derived(view?.reminders.filter((r) => !r.ringing && r.kind === "timer") ?? []);
  // What is still to do comes first.
  const todos = $derived([...(view?.todos ?? [])].sort((a, b) => Number(a.done) - Number(b.done)));
  const finished = $derived(todos.filter((t) => t.done).length);
  const nameOf = (r: ReminderView): string => (r.kind === "alarm" && r.text !== "Alarm" ? `Alarm: ${r.text}` : r.text);

  $effect(() => {
    if (timers.every((t) => t.pausedMs !== null)) return;
    now = Date.now();
    const ticking = window.setInterval(() => (now = Date.now()), 500);
    return () => window.clearInterval(ticking);
  });

  function show(next: PlansView): void {
    view = next;
    if (next.problem) message = next.problem;
  }

  async function send(op: Record<string, unknown>): Promise<boolean> {
    message = "";
    try {
      const next = await bridge.invoke<PlansView>("plans_edit", { op });
      show(next);
      return !next.problem;
    } catch (error) {
      message = String(error);
      return false;
    }
  }

  async function remove(id: number | null): Promise<void> {
    if (!(await send(id === null ? { type: "clearFinished" } : { type: "remove", id }))) return;
    editing = null;
    undo = view?.removed ?? "";
    window.clearTimeout(undoTimer);
    undoTimer = window.setTimeout(() => (undo = ""), 10_000);
  }

  async function putBack(): Promise<void> {
    undo = "";
    await send({ type: "putBack" });
  }

  async function edit(id: number, text: string, reminder?: ReminderView): Promise<void> {
    undo = "";
    before = reminder ? { at: boxTime(new Date(reminder.atMs)), choice: choiceFrom(reminder.repeat) } : { at: "", choice: "" };
    editing = { id, text, ...before };
    message = "";
    await tick();
    document.querySelector<HTMLInputElement>(".editing input")?.select();
  }

  async function saveEdit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!editing) return;
    const { id, text, at, choice } = editing;
    const op: Record<string, unknown> = { type: "change", id, text, atMs: null, repeat: null };
    // A time that was not touched is not sent: a snoozed reminder would otherwise move its whole schedule.
    if (at !== before.at || choice !== before.choice) {
      const atMs = new Date(at).getTime();
      if (!Number.isFinite(atMs) || atMs <= Date.now()) {
        message = "Pick a time that is still to come.";
        return;
      }
      op.atMs = atMs;
      if (choice !== "keep") op.repeat = repeatFrom(choice, atMs);
    }
    if (await send(op)) editing = null;
  }

  /** Escape leaves the boxes first; only a second one closes the window. */
  function escape(event: KeyboardEvent): void {
    if (event.key !== "Escape" || !editing) return;
    event.stopPropagation();
    editing = null;
  }

  async function addNote(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (await send({ type: "addNote", text: noteText })) noteText = "";
  }

  async function addReminder(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const atMs = new Date(remindAt).getTime(); // the box holds local time
    if (!Number.isFinite(atMs) || atMs <= Date.now()) {
      message = "Pick a time that is still to come.";
      return;
    }
    if (await send({ type: "add", text: remindText, atMs, repeat: repeatFrom(repeat, atMs) })) {
      remindText = "";
      remindAt = dueSoon(new Date());
      repeat = "once";
    }
  }

  async function addTimer(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (await send({ type: "addTimer", text: timerText, ms: timerMinutes * 60_000 })) timerText = "";
  }

  async function addTodo(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (await send({ type: "addTodo", text: todoText })) todoText = "";
  }

  onMount(() => {
    const refresh = (): void => {
      bridge.invoke<PlansView>("plans_get").then(show, (error) => (message = String(error)));
    };
    void bridge.on("plans-changed", refresh);
    refresh();
    return () => window.clearTimeout(undoTimer);
  });
</script>

{#snippet repeats(keep: string)}
  {#if keep}<option value="keep">{keep}</option>{/if}
  <option value="once">Once</option>
  <option value="daily">Every day</option>
  <option value="weekdays">Weekdays</option>
  <option value="weekly">Every week</option>
  <option value="otherday">Every other day</option>
  <option value="monthly">Every month</option>
  <option value="yearly">Every year</option>
{/snippet}

{#snippet editor(what: string, keep = "")}
  {#if editing}
    <form class="stack add editing" onsubmit={saveEdit} onkeydown={escape}>
      <input class="field" bind:value={editing.text} aria-label={what} required maxlength="200" />
      {#if editing.at}
        <input class="field" type="datetime-local" bind:value={editing.at} aria-label="When" required />
        <select class="field" bind:value={editing.choice} aria-label="Repeat">{@render repeats(keep)}</select>
      {/if}
      <div class="line">
        <Button grow onclick={() => (editing = null)}>Cancel</Button>
        <Button type="submit" kind="primary" grow>Save</Button>
      </div>
    </form>
  {/if}
{/snippet}

{#snippet actions(id: number, text: string, reminder?: ReminderView)}
  <Menu
    label="Actions for {text}"
    items={[
      { label: "Edit", onselect: () => edit(id, text, reminder) },
      { label: "Delete", danger: true, onselect: () => remove(id) },
    ]}
  />
{/snippet}

{#snippet todoActions()}
  <Menu small label="Actions for the list" items={[{ label: `Clear ${finished} finished`, danger: true, onselect: () => remove(null) }]} />
{/snippet}

{#snippet bar()}
  {#if message}
    <span class="grow" role="alert">{message}</span>
  {:else if undo}
    <span class="grow removed" role="status">Deleted {undo}</span>
    <Button kind="quiet" tone="accent" onclick={putBack}>Undo</Button>
  {:else}
    <span class="grow">These are not being saved: they will be gone when the app quits.</span>
  {/if}
{/snippet}

<Page footer={message || undo || view?.saved === false ? bar : undefined}>
  {#each ringing as r (r.id)}
    <div role="alert">
      <Card highlight>
        <div class="due">
          <strong>{r.text}</strong>
          <small class="muted">Due {plansWhen(r.atMs, Date.now())}</small>
        </div>
        <div class="line">
          <Button kind="primary" grow onclick={() => send({ type: "done", id: r.id })}>Done</Button>
          <Button grow onclick={() => send({ type: "snooze", id: r.id, minutes: 10 })}>Snooze 10 min</Button>
        </div>
      </Card>
    </div>
  {/each}

  <Card title="Timers">
    {#each timers as t (t.id)}
      {@const left = t.pausedMs ?? t.atMs - now}
      {@const name = timerName(t)}
      <Row tall>
        <div class="grow timer">
          <span class="name">{name}{#if t.pausedMs !== null}<small class="muted">Paused</small>{/if}</span>
          <strong class={["left", { muted: t.pausedMs !== null }]}>{countdown(left)}</strong>
          {#if t.lengthMs > 0}<div class="track" aria-hidden="true"><div style:--left={Math.min(1, left / t.lengthMs)}></div></div>{/if}
        </div>
        <div class="line tight">
          {#if t.pausedMs === null}
            <IconButton icon="pause" label="Pause {name}" title="Pause" onclick={() => send({ type: "pauseTimer", id: t.id })} />
          {:else}
            <IconButton icon="play" label="Resume {name}" title="Resume" onclick={() => send({ type: "resumeTimer", id: t.id })} />
          {/if}
          <Menu
            label="Actions for {name}"
            items={[
              { label: "Add 1 minute", onselect: () => send({ type: "extendTimer", id: t.id, ms: 60_000 }) },
              { label: "Add 5 minutes", onselect: () => send({ type: "extendTimer", id: t.id, ms: 300_000 }) },
              ...(t.lengthMs > 0 ? [{ label: "Start over", onselect: () => send({ type: "restartTimer", id: t.id }) }] : []),
              { label: "Stop timer", danger: true, onselect: () => remove(t.id) },
            ]}
          />
        </div>
      </Row>
    {/each}
    <form class="line add" onsubmit={addTimer}>
      <input class="field grow" bind:value={timerText} placeholder="Tea, pasta, a break…" aria-label="Timer name" maxlength="200" />
      <input class="field minutes" type="number" bind:value={timerMinutes} min="1" max="1440" aria-label="Minutes" required />
      <span class="muted">min</span>
      <Button type="submit" kind="primary">Start</Button>
    </form>
  </Card>

  <Card title="Reminders">
    {#each waiting as r (r.id)}
      {#if editing?.id === r.id}
        {@render editor("Reminder", before.choice === "keep" ? `Keep: ${r.every}` : "")}
      {:else}
        <Row tall>
          <div class="grow">{nameOf(r)}<small class="muted">{plansWhen(r.atMs, Date.now(), r.every)}</small></div>
          {@render actions(r.id, r.text, r)}
        </Row>
      {/if}
    {:else}
      <Row><span class="muted">Nothing coming up.</span></Row>
    {/each}
    <form class="stack add" onsubmit={addReminder}>
      <input class="field" bind:value={remindText} placeholder="Remind me to…" aria-label="Reminder" required maxlength="200" />
      <!-- The date and time gets its own line: its width differs between webviews and it must never be cut off. -->
      <input class="field" type="datetime-local" bind:value={remindAt} aria-label="When" required />
      <div class="line">
        <select class="field grow" bind:value={repeat} aria-label="Repeat">
          {@render repeats("")}
        </select>
        <Button type="submit" kind="primary">Add</Button>
      </div>
    </form>
  </Card>

  <Card title="To do" actions={finished > 0 ? todoActions : undefined}>
    {#each todos as t (t.id)}
      {#if editing?.id === t.id}
        {@render editor("To-do item")}
      {:else}
      <Row tall>
        <label class={["line grow", { ticked: t.done }]}>
          <Checkbox checked={t.done} onchange={(e) => send({ type: "todoDone", id: t.id, done: e.currentTarget.checked })} />
          {t.text}
        </label>
        {@render actions(t.id, t.text)}
      </Row>
      {/if}
    {:else}
      <Row><span class="muted">The list is empty.</span></Row>
    {/each}
    <form class="line add" onsubmit={addTodo}>
      <input class="field grow" bind:value={todoText} placeholder="Add to the list…" aria-label="To-do item" required maxlength="200" />
      <Button type="submit" kind="primary">Add</Button>
    </form>
  </Card>

  <Card title="Notes">
    {#each view?.notes ?? [] as n (n.id)}
      {#if editing?.id === n.id}
        {@render editor("Note")}
      {:else}
        <Row tall>
          <div class="grow">{n.text}</div>
          {@render actions(n.id, n.text)}
        </Row>
      {/if}
    {:else}
      <Row><span class="muted">Where things are, codes, sizes. Ask “where is my passport?” later.</span></Row>
    {/each}
    <form class="line add" onsubmit={addNote}>
      <input class="field grow" bind:value={noteText} placeholder="My passport is in…" aria-label="Note" required maxlength="200" />
      <Button type="submit" kind="primary">Add</Button>
    </form>
  </Card>

  <p class="note">You can also just say “remind me to call mom after dinner” or “add milk to my list”.</p>
</Page>

<style>
  .due {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
  }

  strong {
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  small {
    display: block;
    font-size: var(--text-sm);
  }

  .left {
    display: block;
    font-variant-numeric: tabular-nums;
  }

  .timer {
    padding-block: var(--space-2);
  }

  .name {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    overflow-wrap: anywhere;
  }

  .track {
    height: var(--space-1);
    margin-top: var(--space-1);
    border-radius: var(--radius-pill);
    background: var(--color-track);
    overflow: hidden;
  }

  .track > div {
    height: 100%;
    border-radius: inherit;
    background: var(--color-accent);
    transform: translateX(calc((var(--left) - 1) * 100%));
  }

  .tight {
    gap: 0;
  }

  .minutes {
    flex: none;
    width: calc(var(--space-4) * 4);
  }

  .removed {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .add {
    padding-block: var(--space-3);
  }

  .ticked {
    color: var(--color-muted);
    text-decoration: line-through;
  }
</style>
