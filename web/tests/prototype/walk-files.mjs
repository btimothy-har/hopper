// Plays what the server would do for a walkthrough: it hands out the payload with the files beside it, and takes the
// code from git. `before` and `now` in each folder stand for the two commits.
import { execFile } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("walkthroughs/", import.meta.url));
const PICTURES = { ".svg": "image/svg+xml", ".png": "image/png", ".jpg": "image/jpeg" };
const KINDS = { A: "New", D: "Removed" };

/** Git's own diff of the two folders, each file whole. */
function changeOf(folder) {
  if (!existsSync(join(folder, "now"))) return Promise.resolve([]);
  const how = ["diff", "--no-index", "--no-color", "--no-renames", "--no-ext-diff", "-U100000"];
  return new Promise((resolve) => {
    execFile("git", [...how, "before", "now"], { cwd: folder }, (_, text) => resolve(read(text)));
  });
}

function read(text) {
  return text
    .split(/^diff --git /m)
    .slice(1)
    .map((one) => {
      const [head, ...body] = one.split("\n");
      const path = head.replace(/^.* b\/(before|now)\//, "");
      const kind = body.some((line) => line.startsWith("new file"))
        ? KINDS.A
        : body.some((line) => line.startsWith("deleted file"))
          ? KINDS.D
          : "Changed";
      const start = body.findIndex((line) => line.startsWith("@@"));
      let before = 0;
      let now = 0;
      const lines = [];
      for (const line of start < 0 ? [] : body.slice(start + 1)) {
        const sign = line[0];
        if (sign !== "+" && sign !== "-" && sign !== " ") continue;
        if (sign !== "+") before += 1;
        if (sign !== "-") now += 1;
        const number = sign === "-" ? before : now;
        lines.push({
          key: `${sign === "-" ? "o" : "n"}${number}`,
          number,
          sign,
          text: line.slice(1),
        });
      }
      const count = (sign) => lines.filter((line) => line.sign === sign).length;
      return { path, kind, lines, added: count("+"), removed: count("-") };
    });
}

export const walkFiles = () => ({
  name: "walk-files",
  configureServer({ middlewares }) {
    middlewares.use("/walk", async (request, response) => {
      const [id = "", what = "", ...rest] = decodeURIComponent(request.url ?? "")
        .replace(/\?.*$/, "")
        .split("/")
        .slice(1);
      const folder = join(ROOT, id.replace("~", "/"));
      const path = normalize(rest.join("/"));
      const answer = (status, type, body) => {
        response.writeHead(status, { "content-type": type, "x-content-type-options": "nosniff" });
        response.end(body);
      };
      if (id.includes("..") || path.startsWith("..")) return answer(404, "text/plain", "");
      if (what === "change") {
        return answer(200, "application/json", JSON.stringify(await changeOf(folder)));
      }
      const file = join(folder, what === "source" ? "now" : "", path);
      if (!existsSync(file) || !statSync(file).isFile()) return answer(404, "text/plain", "");
      const body = readFileSync(file);
      const ending = extname(file);
      // A page that stands for a running app. Its origin is its own, so that it reaches nothing of Hopper's.
      if (what === "live" && ending === ".html") {
        response.setHeader("content-security-policy", "sandbox allow-scripts");
        return answer(200, "text/html; charset=utf-8", body);
      }
      answer(200, PICTURES[ending] ?? "text/plain; charset=utf-8", body);
    });
  },
});
