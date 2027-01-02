export interface Book {
  id: number;
  title: string;
}

export async function search(words: string): Promise<Book[]> {
  const answer = await fetch(`/api/books?q=${encodeURIComponent(words)}`);
  return answer.json();
}
