import { render } from "preact";
import { App } from "./App";
import { applyLook } from "./look";
import "./styles/index.css";

applyLook();

const root = document.getElementById("app");
if (root) render(<App />, root);
