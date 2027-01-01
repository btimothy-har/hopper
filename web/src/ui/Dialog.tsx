import type { ComponentChildren } from "preact";
import { useId, useLayoutEffect, useRef, useState } from "preact/hooks";
import { whyOf } from "../words";

/** A form over the page. It closes when it was sent, and stays with the reason when that did not work. */
export function FormDialog({
  title,
  submit,
  onSubmit,
  onClose,
  children,
}: {
  title: string;
  /** The words on the button that sends it. */
  submit: string;
  /** `false` keeps the dialog open, for one that has something to ask before it is done. */
  onSubmit: () => Promise<unknown>;
  onClose: () => void;
  children: ComponentChildren;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const heading = useId();
  const { sending, failure, send } = useSending(onSubmit, onClose);

  useLayoutEffect(() => dialog.current?.showModal(), []);

  return (
    <dialog ref={dialog} class="dialog" aria-labelledby={heading} onClose={onClose}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <h2 id={heading}>{title}</h2>
        {children}
        <Failure message={failure} />
        <div class="buttons">
          <button type="button" class="button" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" class="button strong" disabled={sending}>
            {submit}
          </button>
        </div>
      </form>
    </dialog>
  );
}

/** Runs something that takes a while, once at a time, and keeps the reason when it fails. */
export function useSending(action: () => Promise<unknown>, onDone?: () => void) {
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const busy = useRef(false);

  async function send() {
    if (busy.current) return;
    busy.current = true;
    setSending(true);
    setFailure(null);
    try {
      if ((await action()) !== false) onDone?.();
    } catch (error) {
      setFailure(whyOf(error));
    } finally {
      busy.current = false;
      setSending(false);
    }
  }
  return { sending, failure, send };
}

/** A button that does its one thing at once, with the reason next to it when that did not work. */
export function ActionButton({
  name,
  label,
  look = "button",
  action,
}: {
  name: string;
  /** What a screen reader says, where the name alone does not tell which one it is. */
  label?: string;
  look?: "button" | "button small" | "link";
  action: () => Promise<void>;
}) {
  const { sending, failure, send } = useSending(action);
  return (
    <>
      <button
        type="button"
        class={look}
        aria-label={label}
        disabled={sending}
        onClick={() => void send()}
      >
        {name}
      </button>
      <Failure message={failure} />
    </>
  );
}

export function Failure({ message }: { message: string | null }) {
  if (!message) return null;
  return (
    <p class="failure" role="alert">
      {message}
    </p>
  );
}

/** A box to tick, with its words behind it. */
export function Toggle({
  on,
  onChange,
  children,
}: {
  on: boolean;
  onChange: (on: boolean) => void;
  children: string;
}) {
  return (
    <label>
      <input
        type="checkbox"
        checked={on}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />{" "}
      {children}
    </label>
  );
}

export function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ComponentChildren;
}) {
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: the control is what is put inside
    <label class="field">
      <span class="field-label">{label}</span>
      {children}
      {hint && <span class="field-hint">{hint}</span>}
    </label>
  );
}
