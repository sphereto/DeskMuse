<script lang="ts">
  import { onMount } from "svelte";
  import { dueSoon, plansWhen, repeatFrom, type PlansView } from "../plansview";
  import type { PanelBridge } from "./panelBridge";
  import Button from "./ui/Button.svelte";
  import Card from "./ui/Card.svelte";
  import Checkbox from "./ui/Checkbox.svelte";
  import Page from "./ui/Page.svelte";
  import Row from "./ui/Row.svelte";

  let { bridge }: { bridge: PanelBridge } = $props();

  let view = $state.raw<PlansView | null>(null);
  let message = $state("");
  let remindText = $state("");
  let remindAt = $state(dueSoon(new Date()));
  let repeat = $state("once");
  let todoText = $state("");

  const ringing = $derived(view?.reminders.filter((r) => r.ringing) ?? []);
  const waiting = $derived(view?.reminders.filter((r) => !r.ringing) ?? []);

  function show(next: PlansView): void {
    view = next;
    if (next.problem) message = next.problem;
    else if (!next.saved) message = "These are not being saved: they will be gone when the app quits.";
  }

  async function send(op: Record<string, unknown>): Promise<boolean> {
    message = "";
    try {
      show(await bridge.invoke<PlansView>("plans_edit", { op }));
      return true;
    } catch (error) {
      message = String(error);
      return false;
    }
  }

  async function addReminder(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const atMs = new Date(remindAt).getTime(); // the box holds local time
    if (!Number.isFinite(atMs) || (repeat === "once" && atMs <= Date.now())) {
      message = "Pick a time that is still to come.";
      return;
    }
    if (await send({ type: "add", text: remindText, atMs, repeat: repeatFrom(repeat, atMs) })) remindText = "";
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
  });
</script>

<Page>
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

  <Card title="Reminders">
    {#each waiting as r (r.id)}
      <Row tall>
        <div class="grow">{r.text}<small class="muted">{plansWhen(r.atMs, Date.now(), r.every)}</small></div>
        <Button kind="quiet" aria-label="Delete: {r.text}" onclick={() => send({ type: "remove", id: r.id })}>Delete</Button>
      </Row>
    {:else}
      <Row><span class="muted">Nothing coming up.</span></Row>
    {/each}
    <form class="stack add" onsubmit={addReminder}>
      <input class="field" bind:value={remindText} placeholder="Remind me to…" aria-label="Reminder" required maxlength="200" />
      <!-- The date and time gets its own line: its width differs between webviews and it must never be cut off. -->
      <input class="field" type="datetime-local" bind:value={remindAt} aria-label="When" required />
      <div class="line">
        <select class="field grow" bind:value={repeat} aria-label="Repeat">
          <option value="once">Once</option>
          <option value="daily">Every day</option>
          <option value="weekdays">Weekdays</option>
          <option value="weekly">Every week</option>
          <option value="otherday">Every other day</option>
          <option value="monthly">Every month</option>
        </select>
        <Button type="submit" kind="primary">Add</Button>
      </div>
    </form>
  </Card>

  <Card title="To do">
    {#each view?.todos ?? [] as t (t.id)}
      <Row tall>
        <label class={["line grow", { ticked: t.done }]}>
          <Checkbox checked={t.done} onchange={(e) => send({ type: "todoDone", id: t.id, done: e.currentTarget.checked })} />
          {t.text}
        </label>
        <Button kind="quiet" aria-label="Delete: {t.text}" onclick={() => send({ type: "remove", id: t.id })}>Delete</Button>
      </Row>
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
      <Row tall>
        <div class="grow">{n.text}</div>
        <Button kind="quiet" aria-label="Delete: {n.text}" onclick={() => send({ type: "remove", id: n.id })}>Delete</Button>
      </Row>
    {:else}
      <Row><span class="muted">Say “remember that my passport is in the blue drawer”.</span></Row>
    {/each}
  </Card>

  <p class="note" role="status">{message}</p>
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

  .add {
    padding-block: var(--space-3);
  }

  .ticked {
    color: var(--color-muted);
    text-decoration: line-through;
  }
</style>
