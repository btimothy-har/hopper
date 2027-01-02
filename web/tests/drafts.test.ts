import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { loadDraft, newKey, saveDraft } from "../src/drafts";

let stored: Map<string, string>;

beforeEach(() => {
  stored = new Map();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => stored.get(key) ?? null,
    setItem: (key: string, value: string) => stored.set(key, value),
    removeItem: (key: string) => stored.delete(key),
  });
});
afterEach(() => vi.unstubAllGlobals());

test("a draft comes back with its key, and an empty one leaves nothing", () => {
  saveDraft("conversation:1", { text: "hello", key: "k1" });
  expect(loadDraft("conversation:1")).toEqual({ text: "hello", key: "k1" });
  expect(loadDraft("conversation:2")).toEqual({ text: "" });
  saveDraft("conversation:1", { text: "" });
  expect(stored.size).toBe(0);
});

test.each(["", "null", "7", "{", '{"text":7}'])(
  "what cannot be read counts as empty: %s",
  (value) => {
    stored.set("hopper:draft:x", value);
    expect(loadDraft("x")).toEqual({ text: "" });
  },
);

test("a browser that refuses storage loses nothing that was written in this tab", () => {
  vi.stubGlobal("localStorage", {
    getItem() {
      throw new Error("refused");
    },
    setItem() {
      throw new Error("full");
    },
  });
  saveDraft("refused", { text: "hello" });
  expect(loadDraft("refused")).toEqual({ text: "hello" });
  saveDraft("refused", { text: "" });
  expect(loadDraft("refused")).toEqual({ text: "" });
});

test("what was written in this tab wins over what is stored", () => {
  saveDraft("full", { text: "old" });
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => stored.get(key) ?? null,
    setItem() {
      throw new Error("full");
    },
  });
  saveDraft("full", { text: "new" });
  expect(stored.get("hopper:draft:full")).toContain("old");
  expect(loadDraft("full")).toEqual({ text: "new" });
});

test("keys fit what the API takes and differ", () => {
  expect(newKey()).toMatch(/^[A-Za-z0-9_-]{1,64}$/);
  expect(newKey()).not.toBe(newKey());
});
