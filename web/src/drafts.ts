import { useCallback, useLayoutEffect, useState } from "preact/hooks";

import type { Attachment } from "./wire";

/** Something half written. */
export interface Draft {
  text: string;
  /**
   * Set once this draft has been sent. Sending it again as it is carries the same key, so a post whose answer got
   * lost is never written twice. Changing it makes it another post and drops the key.
   */
  key?: string;
  /** The files that go with it. The server has them already and keeps them for a day. */
  files?: Attachment[];
}

const EMPTY: Draft = { text: "" };

const storageKey = (name: string) => `hopper:draft:${name}`;

// A browser can refuse storage altogether. Drafts then last as long as the page, and typing still works.
function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

/**
 * What was written in this tab, as it would be stored. A browser that is full or refuses storage loses nothing of it
 * for as long as the tab lives.
 */
const held = new Map<string, string | null>();

// Another tab wrote, so it has the newer words.
globalThis.addEventListener?.("storage", ({ key }: StorageEvent) => {
  if (key === null) held.clear();
  else held.delete(key);
});

function parse(stored: string | null): Draft {
  if (stored === null) return EMPTY;
  try {
    const value = JSON.parse(stored) as Partial<Draft> | null;
    if (typeof value?.text !== "string") return EMPTY;
    return {
      text: value.text,
      ...(typeof value.key === "string" && { key: value.key }),
      ...(Array.isArray(value.files) && value.files.length > 0 && { files: value.files }),
    };
  } catch {
    return EMPTY;
  }
}

/** Whether there is nothing in it to keep or to send. */
export const isEmpty = ({ text, files = [] }: Draft) => text.trim() === "" && files.length === 0;

export function loadDraft(name: string): Draft {
  const key = storageKey(name);
  try {
    return parse(held.has(key) ? (held.get(key) ?? null) : (storage()?.getItem(key) ?? null));
  } catch {
    return EMPTY;
  }
}

export function saveDraft(name: string, draft: Draft): void {
  const key = storageKey(name);
  const kept = draft.text === "" && !draft.files?.length ? null : JSON.stringify(draft);
  held.set(key, kept);
  try {
    if (kept === null) storage()?.removeItem(key);
    else storage()?.setItem(key, kept);
  } catch {
    // Full or refused: this tab has it.
  }
}

/** `crypto.randomUUID` is missing on a page served over plain HTTP from another machine. */
export function newKey(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** A draft that survives a reload and follows what is typed in another tab. */
export function useDraft(name: string): [Draft, (draft: Draft) => void] {
  const [draft, setDraft] = useState(() => loadDraft(name));

  useLayoutEffect(() => {
    const follow = (event: StorageEvent) => {
      // `key` is null when everything was cleared at once.
      if (event.key === storageKey(name)) setDraft(parse(event.newValue));
      else if (event.key === null) setDraft(EMPTY);
    };
    window.addEventListener("storage", follow);
    return () => window.removeEventListener("storage", follow);
  }, [name]);

  const change = useCallback(
    (next: Draft) => {
      setDraft(next);
      saveDraft(name, next);
    },
    [name],
  );
  return [draft, change];
}

/** A form that survives a reload: named texts, kept together as one draft. */
export function useDraftFields<T extends Record<string, string>>(name: string, empty: T) {
  const [draft, setDraft] = useDraft(name);
  let kept: Partial<T> = {};
  try {
    kept = JSON.parse(draft.text || "{}") as Partial<T>;
  } catch {
    // Not a form any more, so start with an empty one.
  }
  const fields: T = { ...empty, ...kept };

  return {
    fields,
    change: (changed: Partial<T>) => {
      const next = { ...fields, ...changed };
      const blank = Object.values(next).every((text) => text === "");
      setDraft({ text: blank ? "" : JSON.stringify(next) });
    },
    /** The key to send this form with. The same until something in it, or in what is `chosen` for it, changes. */
    takeKey: (chosen: Partial<T> = {}): string => {
      const text = JSON.stringify({ ...fields, ...chosen });
      const key = text === draft.text && draft.key ? draft.key : newKey();
      setDraft({ text, key });
      return key;
    },
    clear: () => setDraft(EMPTY),
  };
}
