import { mount } from "svelte";
import Bar from "./Bar.svelte";
import { connect } from "./bridge";
import "./base.css";

void connect().then((bridge) => mount(Bar, { target: document.body, props: { bridge } }));
