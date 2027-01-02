// The app on sample data, for looking at it while its source is changed: `pnpm prototype`.
// Nothing here reaches a real Hopper. What is clicked and written is gone when this stops.
import { createServer } from "vite";
import { playForemen } from "./crew.mjs";
import { walkFiles } from "./walk-files.mjs";

const port = Number(process.env.PORT ?? 5180);
const loader = await createServer({
  appType: "custom",
  configFile: false,
  logLevel: "warn",
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
});
const { StandIn } = await loader.ssrLoadModule("/tests/browser/stand-in.ts");
const { fill } = await loader.ssrLoadModule("/tests/prototype/sample.ts");
await loader.close();

const standIn = new StandIn();
fill(standIn.workspace);
playForemen(standIn.workspace);
await standIn.start();

// Signed in here and not in the browser, so the cookie of a real Hopper on this machine is left alone.
const headers = { cookie: `hopper_session=${standIn.newSession()}` };
const vite = await createServer({
  plugins: [walkFiles()],
  server: {
    host: "127.0.0.1",
    port,
    strictPort: true,
    proxy: { "/api": { target: standIn.url, headers } },
  },
});
await vite.listen();
vite.printUrls();
