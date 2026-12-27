// The sky glitch intro: purely for looks. Any problem, a click or Esc goes straight to her.
(async () => {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  const body = document.body;
  const after = (ms) => new Promise((done) => setTimeout(done, ms));
  const finish = () => invoke?.("intro_done");
  addEventListener("pointerdown", finish);
  addEventListener("keydown", (e) => e.key === "Escape" && finish());
  const log = (message) => invoke("renderer_log", { message });
  // Which graphics will draw this. Without a graphics card the animation takes the whole processor.
  const graphics = () => {
    const gl = document.createElement("canvas").getContext("webgl2", { failIfMajorPerformanceCaveat: true });
    if (!gl) return { name: "software only", fast: false };
    const info = gl.getExtension("WEBGL_debug_renderer_info");
    const name = String(gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
    return { name, fast: !/swiftshader|basic render|llvmpipe|software/i.test(name) };
  };
  try {
    const { name, fast } = graphics();
    await log(`intro graphics: ${name}`);
    if (!fast && !(await invoke("intro_forced"))) {
      await log("intro skipped: no graphics card");
      await finish();
      return;
    }
    const bytes = await invoke("read_dev_model");
    await window.__load(new File([bytes], "model.vrm"));
    if (!document.querySelector(".loaded")) throw new Error("the model did not load");
    await invoke("intro_ready");
    await after(350);
    // Cover the loading window with a card of the same size, then that window can go.
    body.classList.add("covering");
    await after(250);
    await invoke("intro_painted");
    body.classList.add("grown");
    await after(600);
    // Choosing the style again starts its animation from the beginning.
    document.querySelector('[data-style="6"]').click();
    body.classList.add("playing");
    await after(5500);
    body.classList.add("gone");
    await after(400);
    await invoke("intro_reveal");
    await after(1600);
  } catch (error) {
    await log(`intro skipped: ${String(error)}`);
  }
  await finish();
})();
