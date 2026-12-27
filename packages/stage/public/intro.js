// The sky glitch intro: purely for looks. Any problem, a click or Esc goes straight to her.
(async () => {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  const body = document.body;
  const after = (ms) => new Promise((done) => setTimeout(done, ms));
  const finish = () => invoke?.("intro_done");
  addEventListener("pointerdown", finish);
  addEventListener("keydown", (e) => e.key === "Escape" && finish());
  try {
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
    await invoke?.("renderer_log", { message: `intro skipped: ${String(error)}` });
  }
  await finish();
})();
