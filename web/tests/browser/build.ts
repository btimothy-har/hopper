import { build } from "vite";

/** Builds the app and the bench once, before any browser test, beside `dist` so that a build there is left alone. */
export default () =>
  build({
    logLevel: "warn",
    build: {
      outDir: ".test",
      rolldownOptions: { input: ["index.html", "tests/bench/index.html"] },
    },
  });
