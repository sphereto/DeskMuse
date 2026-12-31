// Right-click on the character opens a wheel of actions around the pointer. The Stage lets clicks through everywhere
// else, so any right-click that reaches this page is on her. To move it to another app, replace the host below.
import { mount } from "svelte";
import Wheel from "./Wheel.svelte";
import type { Host } from "./wheel";
import "./tokens.css";
import "./fonts.css";

async function start(): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const host: Host = {
    setOpen: (open) => invoke<boolean>("ui_wheel", { open }),
    run: (action) => void invoke("ui_wheel_action", { action }),
    on: (name, handler) => void listen<{ state?: string; visible?: boolean }>(name, (e) => handler(e.payload)),
  };
  mount(Wheel, { target: document.body, props: { host } });
}

if ("__TAURI_INTERNALS__" in window) void start();
