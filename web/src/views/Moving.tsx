import { useRef, useState } from "preact/hooks";
import { api, cache, isGone, mayBeLost, queries } from "../data";
import { sizeWords } from "../files";
import { Failure, Field, FormDialog, useSending } from "../ui/Dialog";
import type { Export, Import } from "../wire";
import { counted, fullTime } from "../words";
import type { NamedWorksite } from "./WorksiteSettings";

const addressOf = ({ id }: Export) => `/api/v1/exports/${id}`;

/** Puts a worksite into one file for another machine, and says what does not come along. */
export function ExportWorksite({ worksite: { key, label } }: { worksite: NamedWorksite }) {
  const [ready, setReady] = useState<Export | null>(null);
  const link = useRef<HTMLAnchorElement>(null);
  const { sending, failure, send } = useSending(async () => {
    setReady(null);
    const file = await api.exportWorksite({ worksite: key });
    setReady(file);
    // With open Jobs the person reads first what stays behind.
    if (file.open_jobs.length === 0) requestAnimationFrame(() => link.current?.click());
  });
  const open = ready?.open_jobs ?? [];
  return (
    <div class="export">
      <button
        type="button"
        class="button small"
        aria-label={`Export ${label}`}
        disabled={sending}
        onClick={() => void send()}
      >
        {sending ? "Preparing the file…" : "Export"}
      </button>
      <Failure message={failure} />
      <div role="status">
        {ready && (
          <>
            {open.length > 0 && (
              <p>
                <strong>Still open: {open.join(", ")}.</strong> A Job does not come along. What it
                did not push stays behind, and its tickets go back to the queue.
              </p>
            )}
            <p>
              <a ref={link} href={addressOf(ready)} download={`${label}.hopper`}>
                {open.length > 0 ? "Save the file all the same" : "Save the file again"}
              </a>{" "}
              <span class="quiet">({sizeWords(ready.size)}, kept here for an hour)</span>
            </p>
            <p class="quiet">
              It holds everything that was written in this worksite, so keep it to yourself.
            </p>
          </>
        )}
      </div>
    </div>
  );
}

/** Adds a worksite out of such a file, once the person has seen what is in it. */
export function ImportDialog({ onClose }: { onClose: () => void }) {
  const [found, setFound] = useState<Import | null>(null);
  const [folder, setFolder] = useState("");
  const [withSetup, setWithSetup] = useState(false);
  const picked = useRef<File | null>(null);
  const picker = useRef<HTMLInputElement>(null);
  const { sending, failure, send } = useSending(async () => {
    const file = picked.current;
    if (!file) return;
    try {
      setFound(await api.sendWorksite(file));
    } catch (error) {
      forget();
      throw error;
    }
  });

  /** A browser says nothing when the file that a field holds is chosen again, so the field is emptied for that. */
  function forget() {
    if (picker.current) picker.current.value = "";
    picked.current = null;
    setFound(null);
    setWithSetup(false);
  }

  return (
    <FormDialog
      title="Add a worksite from another machine"
      submit="Import"
      onClose={onClose}
      onSubmit={async () => {
        if (!found) throw new Error("Wait until you see here what is in the file.");
        const taken = api.takeIn(found.id, { folder: folder.trim(), with_setup: withSetup });
        try {
          await mayBeLost(taken, "Look whether the worksite is there");
        } catch (error) {
          if (isGone(error)) forget();
          throw error;
        }
        for (const { path } of [queries.worksites(), queries.settings()]) cache.again(path);
      }}
    >
      <Field
        label="File"
        hint="The one that Export gave you in the settings there. Take only one that you exported yourself."
      >
        <input
          ref={picker}
          type="file"
          required
          disabled={sending}
          onChange={(event) => {
            picked.current = event.currentTarget.files?.[0] ?? null;
            setFound(null);
            setWithSetup(false);
            void send();
          }}
        />
      </Field>
      <Failure message={failure} />
      <div role="status">
        {sending && <p class="quiet">Reading the file…</p>}
        {found && <Found found={found} />}
      </div>
      {found?.setup && (
        <section class="area" aria-label="Set-up command">
          <h3>Set-up command</h3>
          <p>There, this ran in every new working copy:</p>
          <pre class="command">{found.setup}</pre>
          <label class="check">
            <input
              type="checkbox"
              checked={withSetup}
              onChange={(event) => setWithSetup(event.currentTarget.checked)}
            />
            Run it on this machine too
          </label>
        </section>
      )}
      <Field
        label="Folder"
        hint="The clone of its repository, by its full path on the machine that Hopper runs on."
      >
        <input
          required
          value={folder}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
          onInput={(event) => setFolder(event.currentTarget.value)}
        />
      </Field>
    </FormDialog>
  );
}

function Found({ found }: { found: Import }) {
  const { name, folder, made_at, open_jobs: open } = found;
  const inside = [
    counted(found.channels, "channel"),
    counted(found.tickets, "ticket"),
    counted(found.posts, "post"),
    counted(found.notes, "note"),
    counted(found.routines, "routine"),
  ];
  return (
    <div class="found">
      <p>
        <strong>{name}</strong>, exported on {fullTime(made_at)} from <code>{folder}</code>
      </p>
      <p>{inside.join(", ")}</p>
      {open.length > 0 && (
        <p>
          These Jobs were open: {open.join(", ")}. They are closed here, and their tickets go back
          to the queue.
        </p>
      )}
      {found.had_copies_folder && (
        <p>Its folder for working copies stays there. You can set one here in the settings.</p>
      )}
    </div>
  );
}
