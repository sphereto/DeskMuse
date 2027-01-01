<script lang="ts">
  import { onMount } from "svelte";
  import { fadedReason, splitFacts, type MemoryView } from "../memoryview";
  import type { PanelBridge } from "./panelBridge";
  import Button from "./ui/Button.svelte";
  import Card from "./ui/Card.svelte";
  import Page from "./ui/Page.svelte";
  import Row from "./ui/Row.svelte";
  import Switch from "./ui/Switch.svelte";

  let { bridge }: { bridge: PanelBridge } = $props();

  let view = $state.raw<MemoryView | null>(null);
  let message = $state("");
  let unlockKey = $state("");
  let recoveryKey = $state("");
  let confirming = $state(false);
  let timer = 0;

  const facts = $derived(view ? splitFacts(view) : { active: [], faded: [] });

  // Said without naming a character, since the character can be changed.
  const note = $derived.by(() => {
    if (!view) return "";
    if (view.locked) return "The saved memory could not be opened. It has been left untouched and nothing new is being remembered.";
    const days = view.daysTogether > 1 ? `${view.daysTogether} days together. ` : "";
    const kept = days + (view.turnCount === 1 ? "1 exchange kept" : `${view.turnCount} exchanges kept`);
    if (!view.enabled) return `Off: nothing new is recorded, and no AI is told what is remembered. ${kept} from before.`;
    if (!view.saved) return `${kept}, only until the app quits.`;
    return view.protected
      ? `${kept}, encrypted in a file on this computer.`
      : `${kept}, in an encrypted file, but its key sits unprotected beside it on this system.`;
  });

  const failed = (error: unknown): void => {
    message = String(error);
  };

  async function edit(action: string, extra: { id?: number; key?: string } = {}): Promise<MemoryView | null> {
    message = "";
    try {
      const next = await bridge.invoke<MemoryView>("memory_edit", { action, id: extra.id ?? null, key: extra.key });
      view = next;
      return next;
    } catch (error) {
      failed(error);
      return null;
    }
  }

  async function reload(): Promise<void> {
    view = await bridge.invoke<MemoryView>("memory_get");
  }

  function setRemember(enabled: boolean): void {
    bridge.invoke<MemoryView>("memory_set_enabled", { enabled }).then(
      (next) => (view = next),
      (error) => {
        failed(error);
        void reload().catch(failed);
      },
    );
  }

  async function showKey(): Promise<void> {
    const next = await edit("recoveryKey");
    recoveryKey = next?.recoveryKey ?? "";
  }

  async function unlock(): Promise<void> {
    const next = await edit("unlock", { key: unlockKey });
    if (!next) return;
    message = next.problem ?? "Unlocked.";
    if (!next.problem) unlockKey = "";
  }

  // Wiping everything takes two clicks: the first asks, the second (within five seconds) does it.
  async function forgetAll(): Promise<void> {
    window.clearTimeout(timer);
    if (!confirming) {
      confirming = true;
      timer = window.setTimeout(() => (confirming = false), 5000);
      return;
    }
    confirming = false;
    if (await edit("forgetAll")) message = "Everything has been forgotten.";
  }

  onMount(() => {
    void reload().catch(failed);
    return () => window.clearTimeout(timer);
  });
</script>

{#snippet actions()}
  {#if view?.saved && !view.locked}
    <Button grow onclick={showKey}>Show recovery key</Button>
  {:else}
    <span class="grow"></span>
  {/if}
  <Button kind={confirming ? "secondary" : "quiet"} tone="danger" onclick={forgetAll}>
    {confirming ? (view?.locked ? "Delete for good?" : "Really forget all?") : "Forget everything"}
  </Button>
{/snippet}

<Page footer={view ? actions : undefined}>
  {#if view}
    <Card>
      <Row tall>
        <div class="grow">
          <label for="remember">Remember what we talk about</label>
          <small class="muted">{note}</small>
        </div>
        <Switch id="remember" checked={view.enabled} onchange={(e) => setRemember(e.currentTarget.checked)} />
      </Row>
    </Card>

    {#if view.locked}
      <Card title="Unlock">
        <p class="note">If you wrote down the recovery key, type it here.</p>
        <div class="line unlock">
          <input class="field grow" bind:value={unlockKey} aria-label="Recovery key" autocomplete="off" spellcheck="false" />
          <Button kind="primary" onclick={unlock}>Unlock</Button>
        </div>
      </Card>
    {:else}
      {#if view.coming.length}
        <Card title="Coming up">
          {#each view.coming as c (c.id)}
            <Row tall>
              <span class="grow">{c.sentence}</span>
              <Button kind="quiet" aria-label="Forget: {c.sentence}" onclick={() => edit("forgetComing", { id: c.id })}>Forget</Button>
            </Row>
          {/each}
        </Card>
      {/if}
      <Card title="Remembered">
        {#each facts.active as f (f.id)}
          <Row tall>
            <span class="grow">{f.sentence}</span>
            <Button kind="quiet" aria-label="Forget: {f.sentence}" onclick={() => edit("forget", { id: f.id })}>Forget</Button>
          </Row>
        {:else}
          <Row tall><span class="muted">Nothing yet. Say your name, or where you live.</span></Row>
        {/each}
      </Card>
      {#if facts.faded.length}
        <Card title="Faded (kept, but not used)">
          {#each facts.faded as f (f.id)}
            <Row tall>
              <span class="grow muted">{f.sentence}<small>{fadedReason(f)}</small></span>
              {#if !f.superseded}
                <Button kind="quiet" tone="accent" aria-label="Restore: {f.sentence}" onclick={() => edit("restore", { id: f.id })}>Restore</Button>
              {/if}
              <Button kind="quiet" aria-label="Forget: {f.sentence}" onclick={() => edit("forget", { id: f.id })}>Forget</Button>
            </Row>
          {/each}
        </Card>
      {/if}
      {#if recoveryKey}
        <Card title="Recovery key">
          <p class="mono">{recoveryKey}</p>
          <p class="note">Write this down and keep it somewhere else. It opens the memory if Windows cannot.</p>
        </Card>
      {/if}
    {/if}
  {/if}
  <p class="note" role="status">{message}</p>
</Page>

<style>
  small {
    display: block;
    font-size: var(--text-sm);
  }

  .unlock {
    padding-bottom: var(--space-3);
  }
</style>
