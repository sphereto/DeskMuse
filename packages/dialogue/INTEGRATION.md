# Merging into DeskMuse (instructions for the merging agent)

These steps were applied to a throwaway copy of the original project (not on top of an earlier version of this
component): `pnpm web:check` passed (typecheck, 124 Stage tests, build), and in a browser tab a line typed beside
Koharu, its words fell to the floor line and she looked down at them. Not tried: the Tauri app on Windows, landing on real windows, or listening to the sounds.

1. Copy this folder to `packages/dialogue/` (replace any earlier copy).
2. Run the script below from the repository root, then `pnpm install && pnpm web:check`. Each edit asserts its
   target matches exactly once; if `stage.ts` has changed, make the same edits by hand.

```python
import pathlib
p=pathlib.Path("packages/stage/src/stage.ts"); s=p.read_text()
def rep(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a)); s=s.replace(a,b)
rep('import { SubtitleView } from "./subtitle";','import { DialogueSystem, createBlip } from "@companion/dialogue";')
rep('  private readonly subtitles: SubtitleView;\n','  private readonly dialogue: DialogueSystem;\n  private readonly blip = createBlip({ volume: 0.4 });\n')
rep('    this.subtitles = new SubtitleView(this.scene, this.pxPerMeter);\n','''    this.blip.unlock();
    this.dialogue = new DialogueSystem(this.scene, {
      // No blips over her real voice.
      onBlip: (char, info) => {
        if (!this.mouth.speaking(performance.now())) this.blip(char, info);
      },
      onLand: (speed) => this.blip.land(speed),
      onPop: () => this.blip.pop(),
    });
''')
rep('options.host.onCaption((text, durationMs) => this.subtitles.show(text, durationMs, performance.now()));','''options.host.onCaption((text, durationMs) => {
      if (durationMs <= 0) this.dialogue.clear();
      else this.dialogue.say(text, { interrupt: true, holdSeconds: durationMs / 1000, mood: "neutral" });
    });''')
rep('this.subtitles.show(event.say.text, event.say.durationMs, performance.now());','this.dialogue.say(event.say.text, { interrupt: true });')
rep('    this.subtitles.rescale(this.pxPerMeter);\n','')
rep('!pose.react && this.subtitles.text === null;','!pose.react && !this.dialogue.busy;')
rep('if (this.idle.current || clips.length > 0) fps = Math.max(fps, rates.IDLE);','if (this.idle.current || clips.length > 0 || this.dialogue.busy) fps = Math.max(fps, rates.IDLE);')
rep('    this.subtitles.update(now, dt, head, { width: this.width, height: this.height });\n','')
rep('    this.renderer.render(this.scene, this.camera);\n','''    // After character.update, so the text follows this frame's pose.
    this.dialogue.update({
      dt,
      camera: this.camera,
      viewport: { width: this.width, height: this.height },
      head: character.headPosition(headWorld),
      obstacles: character.segments(),
      // Words land on the taskbar line or on the visible parts of window tops.
      floorY: this.height - this.floorMargin,
      surfaces: this.surfaces.flatMap((perch) =>
        perch.visible.map(([left, right]) => ({ left, right, y: this.height - this.floorMargin - perch.y })),
      ),
    });
    this.renderer.render(this.scene, this.camera);
    this.dialogue.render(this.renderer, this.camera);
''')
rep('pose.react.durationMs) : NEUTRAL;\n','''pose.react.durationMs) : NEUTRAL;
    // What she does about her own words: a glance as they drop, a small start at a sharp line.
    // Anything else that wants her body (a drag, a poke) comes first.
    const spoken = !this.drag?.active && !pose?.react ? this.dialogue.reaction : null;
    const jolt = spoken?.jolt ?? 0;
    const emote = jolt > 0 ? { ...mood, bob: mood.bob + jolt * 0.015, headPitch: mood.headPitch - jolt * 0.2 } : mood;
''')
rep('const emote = !this.drag?.active && pose?.react','const mood = !this.drag?.active && pose?.react')
rep('''      headWorld.z + 2.5, // 2.5 m in front of her, so her eyes converge gently
    );
''','''      headWorld.z + 2.5, // 2.5 m in front of her, so her eyes converge gently
    );
    const glance = spoken?.glance;
    if (glance) {
      const at = { x: glance.x * this.pxPerMeter, y: this.height - glance.y * this.pxPerMeter };
      const down = gazeToward(head, at);
      target.yaw += (THREE.MathUtils.clamp(down.yaw - yaw, -1.2, 1.2) - target.yaw) * glance.weight;
      target.pitch += (down.pitch - target.pitch) * glance.weight;
      this.lookTarget.lerp(new THREE.Vector3(glance.x, glance.y, this.lookTarget.z), glance.weight);
    }
''')
p.write_text(s)
j=pathlib.Path("packages/stage/package.json"); t=j.read_text()
t=t.replace('"dependencies": {\n','"dependencies": {\n    "@companion/dialogue": "workspace:*",\n'); j.write_text(t)
```

3. `packages/stage/src/subtitle.ts` and its test become unused.

## Also do

- **Tell the AI about moods and emphasis.** Add to her system prompt: "Start each reply with one of [neutral]
  [happy] [excited] [sad] [angry] [shy] [surprised]; you may add another where your mood changes. Put *asterisks*
  around a word you want to stress, sparingly." Strip this markup anywhere else the reply is used (chat log, memory,
  any later voice synthesis): `parseEmphasis(parseMoods(reply, true).text, true).text`.
- **Voice.** She has no voice yet, so nothing here syncs text to audio. The script mutes blips while `mouth` is
  speaking.
- **Audio unlock.** The Stage is click-through, so call `this.blip.unlock()` from `onPointerDown`, or allow autoplay
  with the WebView2 argument `--autoplay-policy=no-user-gesture-required`.
- **Streaming.** The Stage receives whole lines today. For token streaming, send chunks over IPC to `begin()`,
  `push()`, `end()`.
- **Window tops.** The script passes the Stage's visible perch edges as surfaces. Check on Windows that words sit on
  them correctly with display scaling.
- **Docs.** ADR-0019 expects SDF text and window avoidance; this differs on both, so record a new ADR and slice note.
