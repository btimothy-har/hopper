import { build } from "vite";

/** Builds the app once, before any browser test, beside `dist` so that a build there is left alone. */
export default () => build({ logLevel: "warn", build: { outDir: ".test" } });
