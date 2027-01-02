import { useState } from "preact/hooks";
import { search, type Book } from "./api";

export function SearchBox() {
  const [found, setFound] = useState<Book[]>([]);
  return (
    <section>
      <input
        placeholder="Title or author"
        onInput={async (event) => {
          setFound(await search(event.currentTarget.value));
        }}
      />
      <ul>
        {found.map((book) => (
          <li key={book.id}>{book.title}</li>
        ))}
      </ul>
    </section>
  );
}
