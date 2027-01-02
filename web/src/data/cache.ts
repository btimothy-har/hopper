import type { Change } from "../wire";
import type { Query, ReadAs } from "./api";

/** What is known of an answer. It keeps the last good data while a newer one is read or could not be. */
export interface Held<T> {
  data: T | undefined;
  error: Error | null;
}

interface Entry {
  query: Query<unknown>;
  held: Held<unknown>;
  listeners: Set<() => void>;
  reading: boolean;
  /** Something changed while reading, so the answer on its way may be too old. */
  again: boolean;
}

const NOTHING: Held<never> = { data: undefined, error: null };

/** Answers by address, read again when a change touches them and somebody is looking. */
export class Cache {
  private readonly entries = new Map<string, Entry>();

  constructor(private readonly read: (path: string, as?: ReadAs) => Promise<unknown>) {}

  held<T>(query: Query<T>): Held<T> {
    return (this.entries.get(query.path)?.held as Held<T> | undefined) ?? NOTHING;
  }

  watch<T>(query: Query<T>, listener: () => void): () => void {
    let entry = this.entries.get(query.path);
    if (!entry) {
      entry = {
        query: query as Query<unknown>,
        held: NOTHING,
        listeners: new Set(),
        reading: false,
        again: false,
      };
      this.entries.set(query.path, entry);
    }
    const watched = entry;
    const { held, reading } = watched;
    // An answer that is on its way may be from before it was opened.
    const isOld = query.readWhenOpened && watched.listeners.size === 0;
    watched.listeners.add(listener);
    if (isOld || (!reading && (held.data === undefined || held.error))) this.refresh(watched);
    return () => watched.listeners.delete(listener);
  }

  /** Takes in what a write answered with. An answer that is on its way may be older, so it is read once more. */
  put<T>(query: Query<T>, data: T): void {
    const entry = this.entries.get(query.path);
    if (!entry) return;
    entry.held = { data, error: null };
    if (entry.reading) entry.again = true;
    for (const listener of [...entry.listeners]) listener();
  }

  /** Reads one answer again. */
  again(path: string): void {
    const entry = this.entries.get(path);
    if (entry) this.refresh(entry);
  }

  /** Takes in a change that the feed told of. */
  changed(change: Change): void {
    for (const entry of [...this.entries.values()]) {
      const { data } = entry.held;
      // With nothing held yet, an answer may be on its way that does not know of the change.
      if (data === undefined ? entry.reading : entry.query.touchedBy(change, data)) {
        this.refresh(entry);
      }
    }
  }

  /** Changes may have been missed: nothing held can be trusted. */
  reset(): void {
    for (const entry of [...this.entries.values()]) this.refresh(entry);
  }

  /** Forgets everything, for example because the person signed out. */
  clear(): void {
    this.entries.clear();
  }

  private refresh(entry: Entry): void {
    if (entry.reading) {
      entry.again = true;
      return;
    }
    if (entry.listeners.size === 0) {
      // Nobody is looking. The next one who does reads it afresh.
      if (this.entries.get(entry.query.path) === entry) this.entries.delete(entry.query.path);
      return;
    }
    entry.reading = true;
    entry.again = false;
    this.read(entry.query.path, entry.query.as)
      .then(
        (data) => {
          entry.held = { data, error: null };
        },
        (error: unknown) => {
          const why = error instanceof Error ? error : new Error("That could not be read.");
          entry.held = { data: entry.held.data, error: why };
        },
      )
      .then(() => {
        entry.reading = false;
        const again = entry.again;
        for (const listener of [...entry.listeners]) listener();
        if (again) this.refresh(entry);
      });
  }
}
