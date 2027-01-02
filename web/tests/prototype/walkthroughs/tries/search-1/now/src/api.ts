export interface Book {
  id: number;
  title: string;
}

export async function search(words: string, signal?: AbortSignal): Promise<Book[]> {
  const answer = await fetch(`/api/books?q=${encodeURIComponent(words)}`, { signal });
  if (!answer.ok) throw new Error(`The search answered ${answer.status}`);
  return answer.json();
}
