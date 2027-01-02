// The app on sample data, for looking at it while its source is changed: `pnpm prototype`.
// Nothing here reaches a real Hopper. What is clicked and written is gone when this stops.
import { createServer } from "vite";
import { playForemen } from "./crew.mjs";

const port = Number(process.env.PORT ?? 5180);
const loader = await createServer({
  appType: "custom",
  configFile: false,
  logLevel: "warn",
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
});
const { StandIn, policy } = await loader.ssrLoadModule("/tests/browser/stand-in.ts");
const { fill } = await loader.ssrLoadModule("/tests/prototype/sample.ts");
const { Outbox } = await loader.ssrLoadModule("/tests/prototype/outbox.ts");
await loader.close();

const standIn = new StandIn();
fill(standIn.workspace);
playForemen(standIn.workspace);
const outbox = new Outbox(standIn.workspace, () =>
  standIn.tell({ type: "outbox_changed", worksite: "" }),
);
const { workspace } = standIn;
const others = workspace.route.bind(workspace);
workspace.route = (call) => outbox.route(call) ?? others(call);
await standIn.start();

// Signed in here and not in the browser, so the cookie of a real Hopper on this machine is left alone.
const headers = { cookie: `hopper_session=${standIn.newSession()}` };
// Vite sends no policy, and without its own an agent's page would reach whatever it likes.
const closed = {
  name: "closed-page",
  configureServer: ({ middlewares }) => {
    middlewares.use("/closed-page.html", (_request, response, next) => {
      response.setHeader("Content-Security-Policy", policy("CLOSED_POLICY"));
      next();
    });
  },
};
const vite = await createServer({
  plugins: [closed],
  server: {
    host: "127.0.0.1",
    port,
    strictPort: true,
    proxy: { "/api": { target: standIn.url, headers } },
  },
});
await vite.listen();
vite.printUrls();
