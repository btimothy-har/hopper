import { useEffect, useState } from "preact/hooks";
import { api, queries, useQuery, worksitesMoved } from "../data";
import { hrefTo } from "../route";
import { Field, FormDialog } from "../ui/Dialog";
import type { FolderLook, Worksite, WorksiteKey } from "../wire";
import { named } from "../words";

type Named = Pick<Worksite, "key" | "label">;

/** What the person typed, and what the server says that it would mean. */
interface Asked {
  worksite: Named;
  /** Another name, or `null` where that stays. */
  label: string | null;
  folder: WorksiteKey;
  look: FolderLook;
}

async function rename(worksite: WorksiteKey, label: string): Promise<void> {
  try {
    await api.renameWorksite({ worksite, label });
  } finally {
    worksitesMoved();
  }
}

/** The button on a worksite that changes its name and its folder. */
export function ChangePlace({ worksite }: { worksite: Named }) {
  const [editing, setEditing] = useState(false);
  const [asked, setAsked] = useState<Asked | null>(null);
  return (
    <>
      <button
        type="button"
        class="button small"
        aria-label={`Name and folder: ${worksite.label}`}
        onClick={() => setEditing(true)}
      >
        Name and folder
      </button>
      {editing && (
        <PlaceDialog worksite={worksite} onClose={() => setEditing(false)} onAsk={setAsked} />
      )}
      {asked && <SureDialog {...asked} onClose={() => setAsked(null)} />}
    </>
  );
}

function PlaceDialog({
  worksite: now,
  onClose,
  onAsk,
}: {
  worksite: Named;
  onClose: () => void;
  onAsk: (asked: Asked) => void;
}) {
  // As it was when this opened.
  const [worksite] = useState({ key: now.key, label: now.label });
  const [label, setLabel] = useState(worksite.label);
  const [typed, setTyped] = useState(worksite.key);
  const folder = typed.trim();
  const isElsewhere = folder !== worksite.key;
  const name = label.trim();
  const isRenamed = name !== worksite.label;

  return (
    <FormDialog
      title={`Name and folder of ${worksite.label}`}
      submit={isElsewhere ? "Next" : "Save"}
      onClose={onClose}
      onSubmit={async () => {
        if (!isElsewhere) {
          if (isRenamed) await rename(worksite.key, name);
          return;
        }
        const look = await api.lookAtFolder({ worksite: worksite.key, folder });
        onAsk({ worksite, label: isRenamed ? name : null, folder, look });
      }}
    >
      <Field label="Name" hint="The folder's own name when left empty.">
        <input
          value={label}
          autocomplete="off"
          onInput={(event) => setLabel(event.currentTarget.value)}
        />
      </Field>
      <Field
        label="Folder"
        hint={
          "The full path on the machine that Hopper runs on. Change it after you moved or renamed the repository " +
          "there. Hopper moves no folder itself."
        }
      >
        <input
          required
          value={typed}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
          onInput={(event) => setTyped(event.currentTarget.value)}
        />
      </Field>
      {isElsewhere && (
        <p class="quiet">Next, you see what this means. Nothing is changed before you say yes.</p>
      )}
    </FormDialog>
  );
}

/** What another folder means, before the yes. */
function SureDialog({
  worksite,
  label,
  folder,
  look: { kin, restarts, new_checkout },
  onClose,
}: Asked & { onClose: () => void }) {
  const [sure, setSure] = useState(false);
  return (
    <FormDialog
      title={`Change the folder of ${worksite.label}`}
      submit="Change the folder"
      onClose={onClose}
      onSubmit={async () => {
        try {
          await api.changeFolder({ worksite: worksite.key, folder, label, sure });
        } finally {
          // Also after a failure: an answer can get lost although it is done.
          worksitesMoved();
        }
      }}
    >
      <dl class="facts">
        <div>
          <dt>From</dt>
          <dd>
            <code>{worksite.key}</code>
          </dd>
        </div>
        <div>
          <dt>To</dt>
          <dd>
            <code>{folder}</code>
          </dd>
        </div>
      </dl>
      {kin === "same" && <p>This is the same repository.</p>}
      {kin === "clone" && <p>This is another clone of the worksite's repository.</p>}
      {kin === "unknown" && (
        <p>
          <strong>Hopper cannot tell whether this is the same repository.</strong> Look at the path
          once more.
        </p>
      )}
      {restarts.length > 0 ? (
        <p>
          <strong>This restarts {named(restarts.map((person) => ({ person })))} once.</strong> What
          they are in the middle of is cut off, and they go on in the same conversation. You may
          have to confirm in their terminals that you trust the new folder before they go on.
        </p>
      ) : (
        <p>No agent runs in it now, so none is restarted.</p>
      )}
      {new_checkout && (
        <p>
          The Foreman gets a new checkout there. Anything that is only in its old one stays there.
        </p>
      )}
      <p>
        Channels, tickets, notes, routines and settings stay as they are, and old links go on
        working.
      </p>
      {kin === "unknown" && (
        <label class="check">
          <input
            type="checkbox"
            required
            checked={sure}
            onChange={(event) => setSure(event.currentTarget.checked)}
          />
          I am sure that this is the right folder
        </label>
      )}
    </FormDialog>
  );
}

/** On the page of a Foreman, when the folder of its worksite is not on the machine. */
export function FolderGone({ worksite }: { worksite: WorksiteKey }) {
  const folder = useQuery(queries.folder(worksite));
  // Nothing tells of a folder that goes, so what is held from an earlier visit may be old.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the page opens
  useEffect(() => {
    if (folder.data) folder.retry();
  }, [worksite]);
  if (folder.data?.is_there !== false) return null;
  return (
    <p class="failure" role="status">
      The folder of this worksite, {worksite}, is not there. If it is on a disk, connect the disk.
      If you moved or renamed the repository, change the folder in{" "}
      <a href={hrefTo({ view: "settings", tab: "worksites" })}>Settings, under Worksites</a>.
    </p>
  );
}
