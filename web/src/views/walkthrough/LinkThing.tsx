import { safeHref } from "../../markdown";

/**
 * Something that runs, opened in a tab of its own. It is not shown in a frame here: the app's policy would have to
 * allow addresses on this machine, and then an agent's own page could leave for them too, which is to reach nothing. On
 * a phone such an address leads to the phone.
 */
export function LinkThing({ url }: { url: string }) {
  const href = safeHref(url);
  return (
    <p class="thing-link">
      <span>{url}</span>
      {href && (
        <a class="button small" href={href} target="_blank" rel="noopener noreferrer">
          Open ↗
        </a>
      )}
    </p>
  );
}
