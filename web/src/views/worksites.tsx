import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { type Answer, api, cache, queries, useQuery } from "../data";
import { hue } from "../ui/bits";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { Worksite, WorksiteKey } from "../wire";
import { ImportDialog } from "./Moving";

/** Something from every worksite, in a group for each. */
export function ByWorksite<T>({
  answer,
  children,
}: {
  answer: Answer<T>;
  children: (worksite: Worksite, data: T) => ComponentChildren;
}) {
  const worksites = useQuery(queries.worksites());
  return (
    <Loaded answer={worksites}>
      {(held) => (
        <Loaded answer={answer}>
          {(data) => (
            <>
              {held.worksites.length === 0 && (
                <p class="quiet">Add a worksite to start: a repository, or a folder in one.</p>
              )}
              {held.worksites.map((worksite) => children(worksite, data))}
            </>
          )}
        </Loaded>
      )}
    </Loaded>
  );
}

/** The mark of a worksite and its name, the same wherever it is shown. */
export function WorksiteMark({
  worksite,
  size = "",
}: {
  worksite: WorksiteKey;
  size?: "" | "small" | "large";
}) {
  const worksites = useQuery(queries.worksites()).data?.worksites ?? [];
  // By its position, so that the first few never look alike. A new one comes last and changes no other.
  const index = worksites.findIndex((one) => one.key === worksite);
  const label = worksites[index]?.label;
  if (!label) return null;
  return (
    <span class={`worksite ${size}`} title={worksite}>
      <span class={`worksite-tile ${hue(index)}`} aria-hidden="true">
        {label.charAt(0).toUpperCase()}
      </span>
      <span class="worksite-name">{label}</span>
    </span>
  );
}

/** The button that adds one, with its form. */
export function AddWorksite({ look }: { look: "button small" | "button strong" | "link" }) {
  const [adding, setAdding] = useState<"new" | "moved" | null>(null);
  const close = () => setAdding(null);
  return (
    <>
      <button type="button" class={look} onClick={() => setAdding("new")}>
        Add a worksite
      </button>
      {adding === "new" && <AddDialog onClose={close} onMoved={() => setAdding("moved")} />}
      {adding === "moved" && <ImportDialog onClose={close} />}
    </>
  );
}

function AddDialog({ onClose, onMoved }: { onClose: () => void; onMoved: () => void }) {
  const [key, setKey] = useState("");
  const [label, setLabel] = useState("");
  return (
    <FormDialog
      title="Add a worksite"
      submit="Add"
      onClose={onClose}
      onSubmit={async () => {
        await api.addWorksite({ key: key.trim(), label: label.trim() || null });
        cache.again(queries.worksites().path);
        cache.again(queries.conversations().path);
      }}
    >
      <p>
        A worksite is a repository, or a folder in one. It has its own tickets, channels and
        Foreman, which comes online with your first message.
      </p>
      <p>
        <button type="button" class="link" onClick={onMoved}>
          Bring one from another machine
        </button>
      </p>
      <Field label="Folder" hint="The full path on the machine that Hopper runs on.">
        <input
          required
          value={key}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
          onInput={(event) => setKey(event.currentTarget.value)}
        />
      </Field>
      <Field label="Name" hint="The folder's own name when left empty.">
        <input
          value={label}
          autocomplete="off"
          onInput={(event) => setLabel(event.currentTarget.value)}
        />
      </Field>
    </FormDialog>
  );
}
