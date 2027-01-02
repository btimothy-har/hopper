import { type ComponentChildren, createContext } from "preact";
import { useContext, useMemo } from "preact/hooks";
import { usePhone } from "../../ui/phone";
import {
  type About,
  between,
  placeComments,
  placesOf,
  type Subject,
  type Written,
} from "../../walkthrough/comments";
import type { Place } from "../../walkthrough/places";
import { CommentCard, NewComment } from "./Comments";
import { useCommenting } from "./commenting";

/** What the places of a subject are drawn with. */
interface Choosing {
  /** Whether a comment is being written on that place, or there is one. */
  lookOf: (key: string) => "chosen" | "commented" | undefined;
  choose: (key: string) => void;
  /** What stands under a line or a row: its comments, and the one that is being written. */
  under: (key: string) => ComponentChildren;
}

const ChoosingContext = createContext<Choosing>({
  lookOf: () => undefined,
  choose: () => {},
  under: () => null,
});
export const useChoosing = () => useContext(ChoosingContext);

/** Pressing these does what they are for, or is about a comment that is there already. */
const OTHERS = "a, button:not(.place-button), input, textarea, select, summary, .comment";

/** Whoever marks words to copy them does not choose a place. */
const isSelecting = () => getSelection()?.isCollapsed === false;

const placeIn = (target: EventTarget | null): string | undefined => {
  if (!(target instanceof Element) || target.closest(`${OTHERS}, .comment-editor`)) return;
  const place = target.closest<HTMLElement | SVGElement>("[data-place], [data-key]");
  return place?.dataset.place ?? place?.dataset.key;
};

/** The arrow keys go from one place to the next, so that the Tab key does not stop at every line. */
function onArrow(event: KeyboardEvent & { currentTarget: HTMLElement }) {
  const by = { ArrowUp: -1, ArrowDown: 1 }[event.key];
  if (!by || !(event.target instanceof Element) || !event.target.matches(".place-button")) return;
  const all = [...event.currentTarget.querySelectorAll<HTMLElement>(".place-button")];
  all[all.indexOf(event.target as HTMLElement) + by]?.focus();
  event.preventDefault();
}

/**
 * Something whose places can be commented on: a press on one begins a comment there. In a list the comments stand under
 * the last place that each is about, and in everything else under the whole of it.
 */
export function Places({
  subject,
  shown,
  children,
}: {
  subject: Subject;
  /** The keys of the places that are on the page, in their order, where that is not all of them. */
  shown?: string[];
  children: ComponentChildren;
}) {
  const { comments, writing, write } = useCommenting();
  const phone = usePhone();
  const keys = useMemo(() => shown ?? subject.places.map(({ key }) => key), [shown, subject]);
  const placed = useMemo(() => {
    const isShown = new Set(keys);
    return placeComments(subject, comments, (key) => isShown.has(key));
  }, [subject, comments, keys]);
  const mine = writing?.slot === subject.slot ? writing : null;

  const choosing = useMemo((): Choosing => {
    const find = (key: string | null | undefined) =>
      subject.places.find((place) => place.key === key);
    const chosen = mine ? placesOf(subject, mine.about) : [];
    const chosenKeys = new Set(chosen.map(({ key }) => key));
    const last = chosen.at(-1)?.key;
    const take = (first: Place, last: Place, anchor: string) =>
      write({ slot: subject.slot, about: subject.from(first, last), anchor });
    /** One more above or below, of those that are on the page. */
    const stretch = (by: -1 | 1) => {
      const end = by < 0 ? chosen[0] : chosen.at(-1);
      const next = find(keys[keys.indexOf(end?.key ?? "") + by]);
      const [first, last] = [chosen[0], chosen.at(-1)];
      if (!next || !first || !last) return;
      if (by < 0) take(next, last, last.key);
      else take(first, next, first.key);
    };
    return {
      lookOf: (key) =>
        chosenKeys.has(key) ? "chosen" : placed.commented.has(key) ? "commented" : undefined,
      choose: (key) => {
        const place = find(key);
        if (!place) return;
        const anchor = subject.list && subject.list !== "part" ? find(mine?.anchor) : undefined;
        const all = anchor ? between(subject, anchor, place) : [place];
        take(all[0] ?? place, all.at(-1) ?? place, anchor?.key ?? key);
      },
      under: (key) => {
        if (!subject.list) return null;
        const here = placed.at.get(key);
        const isHere = key === last;
        if (!here && !isHere) return null;
        return (
          <>
            {here?.map((comment) => (
              <CommentCard key={comment.number} comment={comment} />
            ))}
            {isHere && (
              // On a phone the keyboard would cover what is still to be chosen.
              <NewComment
                subject={subject}
                isFocused={!phone || subject.list === "part"}
                head={
                  subject.list !== "part" && (
                    <Stretch what={subject.list} places={chosen} onStretch={stretch} />
                  )
                }
              />
            )}
          </>
        );
      },
    };
  }, [subject, placed, mine, write, keys, phone]);

  const isOnWhole = mine !== null && placesOf(subject, mine.about).length === 0;
  const onWhole = (
    <>
      {placed.whole.map((comment) => (
        <CommentCard key={comment.number} comment={comment} where={whereIn(subject, comment)} />
      ))}
      {isOnWhole && <NewComment subject={subject} />}
    </>
  );
  return (
    <ChoosingContext.Provider value={choosing}>
      {subject.list && onWhole}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: the buttons in it do the same */}
      <div
        class="places"
        onClick={({ target }) => {
          const key = placeIn(target);
          if (key && !isSelecting()) choosing.choose(key);
        }}
        onKeyDown={onArrow}
      >
        {children}
      </div>
      {!subject.list && (
        <Under subject={subject} placed={[...placed.at.values()].flat()} whole={placed.whole} />
      )}
    </ChoosingContext.Provider>
  );
}

/** What a comment is about, where it does not stand at its place. */
function whereIn({ whole }: Subject, { place, label }: Written): string | undefined {
  if (!("at" in place) || place.at === null) return undefined;
  if (place.on === "thing" && whole.on === "thing" && place.at.first.words) {
    return place.at.first.words;
  }
  return label;
}

/** The comments on something whose places have no room for them between each other. */
function Under({
  subject,
  placed,
  whole,
}: {
  subject: Subject;
  placed: Written[];
  whole: Written[];
}) {
  const { writing, write } = useCommenting();
  const mine = writing?.slot === subject.slot ? writing : null;
  const [place] = mine ? placesOf(subject, mine.about) : [];
  const all = [...whole, ...placed].sort((a, b) => a.number - b.number);
  return (
    <>
      {all.map((comment) => (
        <CommentCard key={comment.number} comment={comment} where={whereIn(subject, comment)} />
      ))}
      {mine && (
        <NewComment
          subject={subject}
          head={
            subject.places.length > 0 && (
              <select
                class="comment-place"
                aria-label="Where"
                value={place?.key ?? ""}
                onChange={({ currentTarget: { value } }) => {
                  const found = subject.places.find(({ key }) => key === value);
                  const about: About = found ? subject.from(found, found) : subject.whole;
                  write({ slot: subject.slot, about, anchor: null });
                }}
              >
                <option value="">All of it</option>
                {subject.places.map(({ key, text, number }) => (
                  <option key={key} value={key}>
                    {text.trim() || number}
                  </option>
                ))}
              </select>
            )
          }
        />
      )}
    </>
  );
}

/** Which lines are chosen, and one more at either end. */
function Stretch({
  what,
  places,
  onStretch,
}: {
  what: "line" | "row";
  places: Place[];
  onStretch: (by: -1 | 1) => void;
}) {
  const [first, last] = [places[0], places.at(-1)];
  const name = what === "line" ? "Line" : "Row";
  return (
    <div class="comment-range">
      <strong>
        {first === last ? `${name} ${first?.number}` : `${name}s ${first?.number}–${last?.number}`}
      </strong>
      <button type="button" class="button small" onClick={() => onStretch(-1)}>
        + ↑<span class="hidden"> One more above</span>
      </button>
      <button type="button" class="button small" onClick={() => onStretch(1)}>
        + ↓<span class="hidden"> One more below</span>
      </button>
    </div>
  );
}
