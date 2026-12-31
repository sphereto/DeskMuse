import { mount } from "svelte";
import History from "./History.svelte";
import { connect } from "./bridge";
import "./base.css";

void connect().then((bridge) => mount(History, { target: document.body, props: { bridge } }));
