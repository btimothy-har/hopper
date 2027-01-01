import { useEffect } from "preact/hooks";
import { queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { FormDialog } from "../ui/Dialog";
import type { FolderLook, Worksite, WorksiteKey } from "../wire";
import { named } from "../words";

/** What another folder means, before the yes. */
export function SureDialog({
  worksite,
  folder,
  look: { restarts, new_checkout },
  onClose,
  onYes,
}: {
  worksite: Pick<Worksite, "key" | "label">;
  folder: WorksiteKey;
  look: FolderLook;
  onClose: () => void;
  onYes: () => Promise<void>;
}) {
  return (
    <FormDialog
      title={`Change the folder of ${worksite.label}`}
      submit="Change the folder"
      onClose={onClose}
      onSubmit={onYes}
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
      <p>Channels, tickets, notes, routines and settings go along, and old links go on working.</p>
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
