// The sky glitch intro: purely for looks. Any problem goes straight to her, and so does doing something twice.
(async () => {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  const body = document.body;
  const after = (ms) => new Promise((done) => setTimeout(done, ms));
  const finish = () => invoke?.("intro_done");
  // A click or a key: the first says how to skip, so one stray click does not; the second skips.
  let acted = false;
  const act = () => {
    if (acted) return finish();
    acted = true;
    document.getElementById("skip").textContent = "Click or press any key again to skip";
    body.classList.add("once");
  };
  addEventListener("pointerdown", act);
  addEventListener("keydown", (e) => e.repeat || act());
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
    const bytes = await invoke("read_model", { builtIn: false });
    await window.__load(new File([bytes], "model.vrm"));
    if (!document.querySelector(".loaded")) throw new Error("the model did not load");
    // The whole screen at once. Choosing the style again starts its animation from the beginning.
    document.querySelector('[data-style="6"]').click();
    // The frame still on the canvas is the end of the animation; show it from the first new one.
    const frames = async (n) => {
      while (n-- > 0) await new Promise(requestAnimationFrame);
    };
    await frames(3);
    body.classList.add("playing");
    await frames(2);
    // It is drawn now and covers the loading window, so that one can go without the desktop flashing up.
    await invoke("intro_painted");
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
