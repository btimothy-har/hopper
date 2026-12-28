import { render } from "preact";
import { App } from "./App";
import { takeLink } from "./data";
import { applyLook } from "./look";
import "./styles/index.css";

applyLook();
takeLink();

const root = document.getElementById("app");
if (root) render(<App />, root);
