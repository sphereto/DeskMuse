import { mount } from "svelte";
import Panel from "./Panel.svelte";
import { connectPanel, type Tab } from "./panelBridge";
import "./base.css";

// `?tab=` is for looking at a page in a plain browser; the app switches pages with an event.
const asked = new URLSearchParams(location.search).get("tab");
const start: Tab = asked === "memory" || asked === "assistant" || asked === "settings" ? asked : "plans";

void connectPanel().then((bridge) => mount(Panel, { target: document.body, props: { bridge, start } }));
