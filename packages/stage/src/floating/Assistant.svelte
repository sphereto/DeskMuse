<script lang="ts">
  import { onMount } from "svelte";
  import { plansWhen } from "../plansview";
  import type { HelperView, PanelBridge } from "./panelBridge";
  import Button from "./ui/Button.svelte";
  import Card from "./ui/Card.svelte";
  import Menu from "./ui/Menu.svelte";
  import Page from "./ui/Page.svelte";
  import Row from "./ui/Row.svelte";

  let { bridge }: { bridge: PanelBridge } = $props();

  let view = $state.raw<HelperView | null>(null);
  let message = $state("");
  let name = $state("");
  let steps = $state("");

  async function send(op: Record<string, unknown>): Promise<boolean> {
    message = "";
    try {
      view = await bridge.invoke<HelperView>("helper_edit", { op });
      message = view.problem ?? "";
      return !view.problem;
    } catch (error) {
      message = String(error);
      return false;
    }
  }

  async function add(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (await send({ type: "addRoutine", name, steps })) name = steps = "";
  }

  onMount(() => {
    // Looking changes nothing, so it is safe to look again each time something did change.
    const refresh = (): void => {
      bridge.invoke<HelperView>("helper_edit", { op: { type: "view" } }).then(
        (next) => (view = next),
        (error) => (message = String(error)),
      );
    };
    void bridge.on("helper-changed", refresh);
    refresh();
  });
</script>

{#snippet logActions()}
  <Menu small label="Actions for what was done" items={[{ label: "Clear this list", danger: true, confirm: "Clear it for good?", onselect: () => send({ type: "clearLog" }) }]} />
{/snippet}

<Page>
  {#if view?.ask}
    {@const ask = view.ask}
    <div role="alert">
      <Card highlight>
        <strong>{ask.title}</strong>
        <p class="detail">{ask.detail}</p>
        <div class="line">
          <Button grow onclick={() => send({ type: "answer", id: ask.id, yes: false })}>Don’t</Button>
          <Button kind="primary" grow onclick={() => send({ type: "answer", id: ask.id, yes: true })}>{ask.yes}</Button>
        </div>
      </Card>
    </div>
  {/if}

  <Card title="Routines">
    {#each view?.routines ?? [] as r (r.name)}
      <Row tall>
        <div class="grow">“{r.name}”<small class="muted">{r.steps.join(", ")}</small></div>
        <Button kind="quiet" tone="accent" aria-label="Run: {r.name}" onclick={() => send({ type: "runRoutine", name: r.name })}>Run</Button>
        <Menu label="Actions for {r.name}" items={[{ label: "Delete", danger: true, confirm: "Delete for good?", onselect: () => send({ type: "forgetRoutine", name: r.name }) }]} />
      </Row>
    {:else}
      <Row><span class="muted">One name for several things at once.</span></Row>
    {/each}
    <form class="stack add" onsubmit={add}>
      <input class="field" bind:value={name} placeholder="When I say… (study time)" aria-label="Name of the routine" required maxlength="40" />
      <div class="line">
        <input class="field grow" bind:value={steps} placeholder="open Notepad, set a timer for 25 minutes" aria-label="What to do" required maxlength="400" />
        <Button type="submit" kind="primary">Add</Button>
      </div>
    </form>
  </Card>
  <p class="note failed" role="status">{message}</p>

  <Card title="Done for you" actions={view?.log.length ? logActions : undefined}>
    {#each view?.log.slice(0, 30) ?? [] as entry, i (i)}
      <Row tall><div class="grow">{entry.what}<small class="muted">{plansWhen(entry.atMs, Date.now())}</small></div></Row>
    {:else}
      <Row><span class="muted">Nothing yet.</span></Row>
    {/each}
    {#if view?.canPutBack}
      <div class="line add"><Button grow onclick={() => send({ type: "putBack" })}>Undo tidying</Button></div>
    {/if}
  </Card>
  <p class="note">Try: drop a file on the character and say “summarize it”, “translate what I copied to Spanish”, or “tidy my downloads”.</p>
</Page>

<style>
  strong {
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
    overflow-wrap: anywhere;
  }

  .detail {
    margin: var(--space-2) 0 var(--space-3);
    overflow-wrap: anywhere;
  }

  small {
    display: block;
    font-size: var(--text-sm);
  }

  .add {
    padding-block: var(--space-3);
  }

  .failed {
    color: var(--color-danger);
  }
</style>
