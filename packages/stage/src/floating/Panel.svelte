<script lang="ts">
  import { onMount } from "svelte";
  import Assistant from "./Assistant.svelte";
  import Memory from "./Memory.svelte";
  import type { HelperView, PanelBridge, Tab } from "./panelBridge";
  import Plans from "./Plans.svelte";
  import Settings from "./Settings.svelte";
  import Header from "./ui/Header.svelte";
  import Tabs from "./ui/Tabs.svelte";

  let { bridge, start }: { bridge: PanelBridge; start: Tab } = $props();

  const TABS: { id: Tab; label: string }[] = [
    { id: "plans", label: "Plans" },
    { id: "memory", label: "Memory" },
    { id: "assistant", label: "Assistant" },
    { id: "settings", label: "Settings" },
  ];
  // svelte-ignore state_referenced_locally
  let tab = $state<Tab>(start);
  // Bumped each time the window is shown again, so the open page reads fresh values.
  let visit = $state(0);

  onMount(() => {
    // A question asked before this page was ready to hear of it.
    void bridge.invoke<HelperView>("helper_edit", { op: { type: "view" } }).then(
      (view) => {
        if (view.ask && tab === "plans") tab = "assistant";
      },
      () => {},
    );
    void bridge.on("ui-panel-tab", (payload) => {
      tab = payload as Tab;
      visit += 1;
    });
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && bridge.hide()} />

<main>
  <Header closeLabel="Close" onclose={() => bridge.hide()}>
    <Tabs tabs={TABS} bind:current={tab} label="Sections" />
  </Header>

  {#key visit}
    {#if tab === "plans"}
      <Plans {bridge} />
    {:else if tab === "memory"}
      <Memory {bridge} />
    {:else if tab === "assistant"}
      <Assistant {bridge} />
    {:else}
      <Settings {bridge} />
    {/if}
  {/key}
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
</style>
