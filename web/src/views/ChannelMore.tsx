import { useState } from "preact/hooks";
import { api, cache, queries } from "../data";
import { ActionButton, Field, FormDialog } from "../ui/Dialog";
import type { Conversation } from "../wire";
import { GENERAL } from "../words";

type Channel = Extract<Conversation, { kind: "channel" }>;

/** What is seldom done with a channel, out of sight on its row until somebody asks for it. */
export function ChannelMore({ channel }: { channel: Channel }) {
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState(false);
  const { id, name } = channel;
  const archived = channel.archived_at !== null;
  return (
    <>
      <button
        type="button"
        class="icon-button channel-more"
        aria-label={`More for #${name}`}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        ⋯
      </button>
      {open && (
        <div class="channel-seldom">
          <button type="button" class="button small" onClick={() => setEditing(true)}>
            Edit #{name}
          </button>
          {/* Every worksite keeps its general channel. */}
          {name !== GENERAL && (
            <>
              <ActionButton
                name={archived ? `Open #${name} again` : `Archive #${name}`}
                look="button small"
                action={async () => {
                  await api.editChannel(id, { archived: !archived });
                  cache.again(queries.posts(id).path);
                  setOpen(false);
                }}
              />
              {!archived && <p class="quiet">It takes no more posts. You can open it again.</p>}
            </>
          )}
        </div>
      )}
      {editing && (
        <EditChannelDialog
          channel={channel}
          onClose={() => {
            setEditing(false);
            setOpen(false);
          }}
        />
      )}
    </>
  );
}

function EditChannelDialog({ channel, onClose }: { channel: Channel; onClose: () => void }) {
  const { id } = channel;
  // What was there when it opened. Only what the person changed is sent.
  const [before] = useState(channel);
  const [name, setName] = useState(before.name);
  const [description, setDescription] = useState(before.description);
  return (
    <FormDialog
      title={`Edit #${before.name}`}
      submit="Save"
      onClose={onClose}
      onSubmit={async () => {
        await api.editChannel(id, {
          ...(name !== before.name && { name }),
          ...(description !== before.description && { description }),
        });
        cache.again(queries.posts(id).path);
      }}
    >
      <Field label="Name">
        <input
          required
          // Agents fall back on it by its name.
          disabled={before.name === GENERAL}
          value={name}
          autocomplete="off"
          onInput={(event) => setName(event.currentTarget.value)}
        />
      </Field>
      <Field label="Description">
        <input
          value={description}
          autocomplete="off"
          onInput={(event) => setDescription(event.currentTarget.value)}
        />
      </Field>
    </FormDialog>
  );
}
