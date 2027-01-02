import { useState } from "preact/hooks";
import type { Book } from "./api";
import { useSearch } from "./useSearch";

export function SearchBox() {
  const [words, setWords] = useState("");
  const { found, state } = useSearch(words);
  return (
    <section>
      <input
        aria-label="Search the library"
        placeholder="Title or author"
        onInput={(event) => setWords(event.currentTarget.value)}
      />
      {state === "looking" && <p role="status">Looking…</p>}
      {state === "failed" && <p role="alert">The search does not answer. Try again in a moment.</p>}
      {state === "done" && found.length === 0 && <p role="status">No book has “{words}”.</p>}
      <ul>
        {found.map((book: Book) => (
          <li key={book.id}>{book.title}</li>
        ))}
      </ul>
    </section>
  );
}
