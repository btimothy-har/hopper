import { useEffect, useRef, useState } from "preact/hooks";
import { isOwnDoing } from "../../data/outbox";
import type { OutboxText } from "../../wire";

/** As long as the second press of a double click takes. A phone does not count presses. */
const DOUBLE = 400;
/** Long enough to see that the buttons are other ones. */
const SECOND = 1000;

/**
 * Whether the buttons under a text take no press, since other ones came in their place. Somebody who was about to press
 * one would do something else than they wanted: send what was just stopped, for example. `shown` is what the person
 * themselves chose to see.
 */
export function usePause(text: OutboxText, shown: string): boolean {
  const { stage, approvals, version } = text.standing;
  const stands = `${stage.state} ${approvals} ${version} ${text.unsent > 0}`;
  const last = useRef({ stands, shown, until: performance.now() + DOUBLE });
  const [, redraw] = useState({});
  if (last.current.stands !== stands || last.current.shown !== shown) {
    const isOwn = last.current.stands === stands || isOwnDoing(text);
    last.current = { stands, shown, until: performance.now() + (isOwn ? DOUBLE : SECOND) };
  }
  const { until } = last.current;
  const left = until - performance.now();
  useEffect(() => {
    if (left <= 0) return;
    const timer = setTimeout(() => redraw({}), left);
    return () => clearTimeout(timer);
  });
  return left > 0;
}
