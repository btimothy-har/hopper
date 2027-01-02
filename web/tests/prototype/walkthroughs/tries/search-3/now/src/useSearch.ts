import { useEffect, useState } from "preact/hooks";
import { search, type Book } from "./api";

const PAUSE = 250;

type State = "idle" | "looking" | "done" | "failed";

/** Searches once the person stops typing. An answer that was overtaken by a newer question is dropped. */
export function useSearch(words: string) {
  const [found, setFound] = useState<Book[]>([]);
  const [state, setState] = useState<State>("idle");
  useEffect(() => {
    if (words.trim().length < 2) {
      setFound([]);
      setState("idle");
      return;
    }
    const stop = new AbortController();
    const timer = setTimeout(async () => {
      setState("looking");
      try {
        setFound(await search(words, stop.signal));
        setState("done");
      } catch {
        if (!stop.signal.aborted) setState("failed");
      }
    }, PAUSE);
    return () => {
      clearTimeout(timer);
      stop.abort();
    };
  }, [words]);
  return { found, state };
}
