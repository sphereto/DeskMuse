<script lang="ts">
  import { onMount } from "svelte";
  import { fieldsFor, formFrom, keyNote, settingsFrom, type FormValues, type SettingsView } from "../aisettings";
  import type { AboutView, HerView, PanelBridge } from "./panelBridge";
  import Button from "./ui/Button.svelte";
  import Card from "./ui/Card.svelte";
  import Menu from "./ui/Menu.svelte";
  import Page from "./ui/Page.svelte";
  import Row from "./ui/Row.svelte";
  import Switch from "./ui/Switch.svelte";
  import { loadStyle, saveStyle, STYLES, type Style } from "./wheel";

  let { bridge }: { bridge: PanelBridge } = $props();

  let her = $state<HerView | null>(null);
  let about = $state<AboutView | null>(null);
  let aboutMessage = $state("");
  let ai = $state.raw<SettingsView | null>(null);
  let form = $state<FormValues>({ provider: "off", model: "", baseUrl: "", cap: "", priceIn: "", priceOut: "" });
  let key = $state("");
  let speechPercent = $state(0);
  let speechMessage = $state("");
  let menuStyle = $state<Style>(loadStyle());
  let herMessage = $state("");
  let aiMessage = $state("");
  let aiFailed = $state(false);

  const showFields = $derived(fieldsFor(form.provider).model);
  const keyIsSafe = $derived(ai?.hasKey === true && ai.keyStorage === "secure");
  const sizeFill = $derived(her ? ((Number(her.size) - 0.6) / (1.5 - 0.6)) * 100 : 0);

  const herFail = (error: unknown): void => {
    herMessage = String(error);
  };

  function say(text: string, failed = false): void {
    aiMessage = text;
    aiFailed = failed;
  }

  async function loadHer(): Promise<void> {
    her = await bridge.invoke<HerView>("her_get");
    herMessage = her.canSave ? "" : "This run does not save these choices.";
  }

  async function loadAi(): Promise<void> {
    ai = await bridge.invoke<SettingsView>("ai_settings_get");
    form = formFrom(ai.settings);
    key = "";
    if (!ai.canSave) say("This run has nowhere to save settings.", true);
  }

  function openPage(page: "releases" | "licences"): void {
    aboutMessage = "";
    bridge.invoke("about_open", { page }).catch((error) => (aboutMessage = String(error)));
  }

  // Each choice here applies as soon as it is made.
  function apply(): void {
    if (!her) return;
    herMessage = "";
    const choices = {
      gravity: her.gravity,
      lifeSimulation: her.lifeSimulation,
      size: Number(her.size),
      alwaysOnTop: her.alwaysOnTop,
      voiceMuted: her.voiceMuted,
      weatherCity: her.weatherCity,
      talkKey: her.talkKey,
      dance: her.dance,
      graphics: her.graphics,
      temperament: her.temperament,
      talksFirst: her.talksFirst,
      bigReminders: her.bigReminders,
      notices: her.notices,
      askBeforeSending: her.askBeforeSending,
    };
    // A key another program owns is refused, so show what is still in force.
    bridge.invoke("her_set", { choices }).catch(async (error) => {
      await loadHer();
      herFail(error);
    });
  }

  async function resetCharacter(): Promise<void> {
    try {
      await bridge.invoke("character_reset");
      await loadHer();
    } catch (error) {
      herFail(error);
    }
  }

  async function getSpeech(): Promise<void> {
    if (!her) return;
    her.speech = "downloading";
    speechPercent = 0;
    speechMessage = "";
    let problem = "";
    try {
      await bridge.invoke("speech_install");
    } catch (error) {
      if (String(error) !== "stopped") problem = `The download did not work: ${String(error)}. You can try again.`;
    }
    await loadHer().catch(herFail);
    speechMessage = problem;
  }

  function setAutostart(input: HTMLInputElement): void {
    herMessage = "";
    bridge.invoke("autostart_set", { enabled: input.checked }).catch((error) => {
      input.checked = !input.checked;
      herFail(error);
    });
  }

  async function save(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const parsed = settingsFrom(form, ai?.settings.remember ?? true);
    if ("error" in parsed) return say(parsed.error, true);
    try {
      await bridge.invoke("ai_settings_save", { settings: parsed.settings, key: key === "" ? null : key });
      await loadAi();
      say("Saved.");
    } catch (error) {
      say(String(error), true);
    }
  }

  async function forgetKey(): Promise<void> {
    try {
      await bridge.invoke("ai_key_forget");
      await loadAi();
      say("Key forgotten.");
    } catch (error) {
      say(String(error), true);
    }
  }

  onMount(() => {
    void bridge.on("speech-progress", (payload) => (speechPercent = (payload as { percent: number }).percent));
    void bridge.on("her-changed", () => void loadHer().catch(herFail));
    void loadHer().catch(herFail);
    void bridge.invoke<AboutView>("about_get").then(
      (view) => (about = view),
      () => {},
    );
    void loadAi().catch((error) => say(String(error), true));
  });
</script>

{#snippet actions()}
  <Button type="submit" form="ai" kind="primary" grow disabled={!ai?.canSave}>Save AI settings</Button>
  {#if ai?.hasKey}<Menu label="Actions for the AI key" items={[{ label: "Forget key", danger: true, confirm: "Forget the key?", onselect: forgetKey }]} />{/if}
{/snippet}

<Page footer={actions}>
  {#if her}
    <Card title="Character">
      <div class="size">
        <div class="between"><label for="size">Size</label><span class="muted">{Math.round(her.size * 100)}%</span></div>
        <input id="size" type="range" min="0.6" max="1.5" step="0.05" bind:value={her.size} onchange={apply} style:--fill="{sizeFill}%" />
      </div>
      <Row>
        <label class="grow" for="temperament">Personality</label>
        <div class="value">
          <select id="temperament" class="field" bind:value={her.temperament} onchange={apply}>
            <option value="sweet">Sweet</option>
            <option value="tsundere">Tsundere</option>
            <option value="cool">Cool (kuudere)</option>
            <option value="shy">Shy (dandere)</option>
            <option value="lively">Lively (genki)</option>
          </select>
        </div>
      </Row>
      <Row><label class="grow" for="talksfirst">Starts conversations</label><Switch id="talksfirst" bind:checked={her.talksFirst} onchange={apply} /></Row>
      <Row><label class="grow" for="bigreminders">Fill the screen when something is due</label><Switch id="bigreminders" bind:checked={her.bigReminders} onchange={apply} /></Row>
      <Row>
        <label class="grow" for="notices">Notice what I’m doing<br /><span class="muted">Only which app is in front, never what is in it. Stays on this PC.</span></label>
        <Switch id="notices" bind:checked={her.notices} onchange={apply} />
      </Row>
      <Row><label class="grow" for="gravity">Fall to the taskbar when let go</label><Switch id="gravity" bind:checked={her.gravity} onchange={apply} /></Row>
      <Row><label class="grow" for="ontop">Always on top</label><Switch id="ontop" bind:checked={her.alwaysOnTop} onchange={apply} /></Row>
      <Row><label class="grow" for="mute">Mute voice</label><Switch id="mute" bind:checked={her.voiceMuted} onchange={apply} /></Row>
      <Row><label class="grow" for="dance">Dance to music</label><Switch id="dance" bind:checked={her.dance} onchange={apply} /></Row>
      <Row>
        <label class="grow" for="graphics">Graphics</label>
        <div class="value">
          <select id="graphics" class="field" bind:value={her.graphics} onchange={apply}>
            <option value="auto">Automatic</option>
            <option value="low">Low</option>
            <option value="medium">Medium</option>
            <option value="high">High</option>
          </select>
        </div>
      </Row>
      <Row>
        <span class="grow">Character</span>
        {#if her.ownCharacter}<Button onclick={resetCharacter}>Change back to Koharu</Button>{:else}<span class="muted">Koharu</span>{/if}
      </Row>
      <p class="note">Automatic graphics save power on battery. To use another character, drop its .vrm file onto her.</p>
      <Row>
        <label class="grow" for="menu-style">Right-click menu</label>
        <div class="value">
          <select id="menu-style" class="field" bind:value={menuStyle} onchange={() => saveStyle(menuStyle)}>
            {#each Object.entries(STYLES) as [id, name] (id)}<option value={id}>{name}</option>{/each}
          </select>
        </div>
      </Row>
    </Card>

    <Card title="General">
      <Row>
        <label for="talkkey">Talk key</label>
        <div class="value">
          <select id="talkkey" class="field" bind:value={her.talkKey} onchange={apply}>
            <option value="ctrl+alt+space">Ctrl + Alt + Space</option>
            <option value="ctrl+shift+space">Ctrl + Shift + Space</option>
            <option value="f9">F9</option>
            <option value="off">Off</option>
          </select>
        </div>
      </Row>
      <Row>
        <label class="grow" for="autostart">Start with Windows</label>
        <Switch id="autostart" checked={her.startWithWindows === true} disabled={her.startWithWindows === null} onchange={(e) => setAutostart(e.currentTarget)} />
      </Row>
      <Row>
        <label for="city">Weather city</label>
        <div class="value"><input id="city" class="field" bind:value={her.weatherCity} onchange={apply} maxlength="80" /></div>
      </Row>
      <p class="note">Weather by <a href="https://open-meteo.com/" target="_blank" rel="noreferrer">Open-Meteo.com</a> (CC BY 4.0), asked only when you do.</p>
    </Card>
    <Card title="Speech recognition">
      <Row>
        <span class="grow">Talk to her with the microphone</span>
        {#if her.speech === "ready"}<span class="muted">Ready</span>
        {:else if her.speech === "downloading"}<Button onclick={() => bridge.invoke("speech_install_stop")}>Stop ({speechPercent}%)</Button>
        {:else if her.speech === "missing"}<Button onclick={getSpeech}>Download (about 150 MB)</Button>
        {:else}<span class="muted">Not available here</span>{/if}
      </Row>
      <p class="note">Understanding you happens on this PC. The download comes from GitHub and Hugging Face.</p>
      {#if speechMessage}<p class="note failed" role="alert">{speechMessage}</p>{/if}
    </Card>
    <p class="note" role="status">{herMessage}</p>
  {/if}

  <Card title="AI">
    {#if ai?.envOverride}
      <p class="note">Environment variables are overriding these saved settings.</p>
    {/if}
    <form id="ai" onsubmit={save}>
      <Row>
        <label for="provider">Service</label>
        <div class="value">
          <select id="provider" class="field" bind:value={form.provider}>
            <option value="off">Off: built-in replies only</option>
            <option value="anthropic">Anthropic</option>
            <option value="openai">OpenAI or a compatible server</option>
          </select>
        </div>
      </Row>
      {#if showFields}
        <Row>
          <label for="key">API key{#if keyIsSafe}<small class="muted">Stored on this PC</small>{/if}</label>
          <div class="value"><input id="key" class="field" type="password" bind:value={key} autocomplete="off" placeholder="never shown again" /></div>
        </Row>
        <!-- Said in full whenever there is something to know beyond "it is stored safely". -->
        {#if ai && !keyIsSafe}<p class="note">{keyNote(ai).replace("until she quits", "until the app quits")}</p>{/if}
        <Row>
          <label for="cap">Monthly cap ($)</label>
          <div class="value"><input id="cap" class="field" bind:value={form.cap} inputmode="decimal" /></div>
        </Row>
      {/if}
    </form>
    {#if her && showFields}
      <Row>
        <label class="grow" for="asksend">Ask before sending a file<br /><span class="muted">Or copied text. An AI on this PC never asks.</span></label>
        <Switch id="asksend" bind:checked={her.askBeforeSending} onchange={apply} />
      </Row>
    {/if}
  </Card>
  <p class={["note", { failed: aiFailed }]} role="status">{aiMessage}</p>

  <details>
    <summary>Model, pricing and advanced</summary>
    <div class="stack more">
      {#if showFields}
        <Card title="Model and pricing">
          <div class="stack pad">
            <label>Model <input class="field" form="ai" bind:value={form.model} placeholder="default for the service" /></label>
            <label>Server address <input class="field" form="ai" bind:value={form.baseUrl} placeholder="blank = the service's own" /></label>
            <div class="line">
              <label class="grow">$ per M input <input class="field" form="ai" bind:value={form.priceIn} inputmode="decimal" placeholder="auto" /></label>
              <label class="grow">$ per M output <input class="field" form="ai" bind:value={form.priceOut} inputmode="decimal" placeholder="auto" /></label>
            </div>
          </div>
        </Card>
      {/if}
      {#if her}
        <Card title="Animation clips">
          <p class="note">Drop .vrma animation files onto her. They are kept in this folder:</p>
          <p class="mono">{her.clipsFolder ?? "(this run has no folder)"}</p>
          <p class="note">In use: {her.clips.join(", ") || "none"}</p>
          <p class="note">Names: idle.stand, idle.look_around, idle.shift_weight, idle.stretch, idle.tilt_head, idle.yawn, reaction.pat, reaction.poke, reaction.alert, gesture.talk, sit.edge, sit.floor, sleep.floor, held.dangle, dance, due.knock. For several clips in one place, add a name: dance.salsa, dance.shuffle.</p>
          <Row><label class="grow" for="life">Life simulation (no longer developed)</label><Switch id="life" bind:checked={her.lifeSimulation} onchange={apply} /></Row>
        </Card>
      {/if}
    </div>
  </details>

  {#if about}
    <Card title="About">
      <Row>
        <span class="grow">DeskMuse {about.version}</span>
        <Button onclick={() => openPage("releases")}>New versions</Button>
        {#if about.licences}<Button onclick={() => openPage("licences")}>Licences</Button>{/if}
      </Row>
    </Card>
    {#if aboutMessage}<p class="note failed" role="status">{aboutMessage}</p>{/if}
  {/if}
</Page>

<style>
  .size {
    padding-block: var(--space-2);
    border-bottom: 1px solid var(--color-line);
  }

  .between {
    display: flex;
    justify-content: space-between;
  }

  input[type="range"] {
    appearance: none;
    width: 100%;
    height: var(--space-5);
    margin: var(--space-1) 0 0;
    background: linear-gradient(to right, var(--color-accent) var(--fill), var(--color-track) var(--fill)) center / 100% 4px
      no-repeat;
    cursor: pointer;
  }

  input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    width: var(--size-icon);
    height: var(--size-icon);
    border-radius: var(--radius-pill);
    background: var(--color-accent);
  }

  label small {
    display: block;
    font-size: var(--text-sm);
  }

  /* The right-hand column: every value box is the same width. */
  .value {
    width: 200px;
    flex: none;
  }

  form > :global(* + .row) {
    border-top: 1px solid var(--color-line);
  }

  summary {
    cursor: pointer;
    padding-inline: var(--space-1);
    color: var(--color-muted);
    font-weight: var(--weight-medium);
  }

  .more {
    margin-top: var(--space-3);
  }

  .pad {
    padding-block: var(--space-2);
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .pad input {
    margin-top: var(--space-1);
    font-size: var(--text-md);
    color: var(--color-ink);
  }
</style>
