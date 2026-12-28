import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

// Every size and distance hangs on a named value of `styles/look.css`, or the settings of a browser
// pass it by. This reads the other style files for one that does not.

/** A length that stays what it is whatever a browser chose. `em`, `%` and the like follow what does. */
const FIXED = /(?<![\w.-])-?(\d*\.)?\d+(rem|px|pt|pc|cm|mm|in|q)(?![\w-])/gi;
const NAMED = /^ \* var\(--(text-scale|room|control-room)\)/;
/** Lines, corners and shadows are not sizes. */
const SHAPE = /^(border|outline)(-|$)|^(box-shadow|clip-path)$/;
/** A hairline, and the box that hides something. */
const HAIR = /^-?1px$/;

/** The declarations of a style sheet that write a size or a distance out. */
function writtenOut(css: string): string[] {
  const found: string[] = [];
  const bare = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const [, declaration = ""] of bare.matchAll(/([^{};]+)(?=[;}])/g)) {
    const colon = declaration.indexOf(":");
    if (colon < 0 || declaration.trim().startsWith("@")) continue;
    const property = declaration.slice(0, colon).trim();
    const value = declaration
      .slice(colon + 1)
      .replace(/\s+/g, " ")
      .trim();
    if (SHAPE.test(property)) continue;
    const fixed = [...value.matchAll(FIXED)].some(
      (length) =>
        Number.parseFloat(length[0]) !== 0 &&
        !HAIR.test(length[0]) &&
        !NAMED.test(value.slice(length.index + length[0].length)),
    );
    // The `font` shorthand can hide a height of a line that the spacing should set.
    const line = property === "font" && /\/ ?\d/.test(value);
    if (fixed || line) found.push(`${property}: ${value}`);
  }
  return found;
}

const src = fileURLToPath(new URL("../src/", import.meta.url));
const look = readFileSync(`${src}styles/look.css`, "utf8");
/** The names of the text sizes: every `--text-*` of the named values but the factor itself. */
const NAMES = [...look.matchAll(/(--text-(?!scale:)[\w-]+):/g)].map(([, name = ""]) => name);
const styles = readdirSync(src, { recursive: true, encoding: "utf8" }).filter(
  (file) => file.endsWith(".css") && !file.endsWith("look.css"),
);

/**
 * The declarations of a style sheet that give text a size which is not one of the names. `inherit`, and a
 * size in `em` or `%`, follow the text around them. Other things that grow with the text, such as icons,
 * avatars, badges and widths, may still be a number times `--text-scale`.
 */
function unnamedText(css: string): string[] {
  const size = `(var\\((${NAMES.join("|")})\\)|[\\d.]+(em|%))`;
  const allowed: Record<string, RegExp> = {
    "font-size": new RegExp(`^(inherit|${size})( !important)?$`),
    // The shorthand has the size before the height of the line or the family.
    font: new RegExp(`^(inherit$|([a-z0-9]+ )*${size} )`),
  };
  const bare = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const declarations = bare.matchAll(/(?<=[{;]\s*)([\w-]+)\s*:([^{};]+)(?=[;}])/g);
  return [...declarations].flatMap(([, property = "", written = ""]) => {
    const value = written.replace(/\s+/g, " ").trim();
    // A name is given its size in `look.css` alone.
    const renamed = NAMES.includes(property);
    return renamed || allowed[property]?.test(value) === false ? [`${property}: ${value}`] : [];
  });
}

describe("the style files", () => {
  it("write no size or distance outside the named values", () => {
    expect(styles.length).toBeGreaterThan(10);
    const found = styles.flatMap((file) =>
      writtenOut(readFileSync(src + file, "utf8")).map((one) => `${file}: ${one}`),
    );
    expect(found, "hang each on a value of styles/look.css").toEqual([]);
  });

  it.each([
    "a { font-size: 0.875rem; }",
    "a { padding: calc(1rem * var(--room)) 1rem; }",
    "a { margin-top: -4px }",
    "a { width: min(100%, 26rem); }",
    "@media (max-width: 40rem) { a { height: 2rem; } }",
    "a { --gap: 0.5rem; }",
    "a { font:\n    calc(1rem * var(--text-scale)) / 1.4 serif; }",
    "a { gap: calc(1rem * var(--other)); }",
  ])("are told of %s", (css) => {
    expect(writtenOut(css)).toHaveLength(1);
  });

  it("are left alone with what hangs on a name, follows the text or is no size", () => {
    const css = `
      a { padding: calc(-0.75rem * var(--room)) 0 0.1em 15dvh; width: var(--list-width); }
      a:hover { border: 1px solid; border-radius: 0.5rem; box-shadow: 0 0.125rem 0.5rem red; }
      .hidden { width: 1px; bottom: env(safe-area-inset-bottom, 0px); }
    `;
    expect(writtenOut(css)).toEqual([]);
  });
});

describe("a text size", () => {
  it("is one of the names in every style file", () => {
    expect(NAMES.length).toBeGreaterThan(1);
    const found = styles.flatMap((file) =>
      unnamedText(readFileSync(src + file, "utf8")).map((one) => `${file}: ${one}`),
    );
    expect(found, `take one of ${NAMES.join(", ")}`).toEqual([]);
  });

  it.each([
    "a { font-size: calc(0.9rem * var(--text-scale)); }",
    "a { font-size: calc(var(--text-body) * 1.1); }",
    "a { font-size: 1rem }",
    "a { font-size: var(--text-huge); }",
    "a { font-size: large; }",
    "a { font:\n    calc(1rem * var(--text-scale)) / var(--line) serif; }",
    "a { font: 600 1rem serif; }",
    "a { --text-body: 2em; }",
  ])("is missed in %s", (css) => {
    expect(unnamedText(css)).toHaveLength(1);
  });

  it("may be a name or follow the text around it, and other things may be a number", () => {
    const css = `
      a { font-size: var(--text-small); font-weight: 600; }
      b { font: var(--text-body) / var(--line) system-ui, sans-serif; }
      code { font: 0.875em ui-monospace, monospace; }
      input { font: inherit; }
      .icon { width: calc(1.375rem * var(--text-scale)); max-width: calc(40rem * var(--text-scale)); }
    `;
    expect(unnamedText(css)).toEqual([]);
  });
});
