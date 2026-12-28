import { useState } from "preact/hooks";
import { api, cache, queries } from "../data";
import { ActionButton } from "../ui/Dialog";
import type { Conversation } from "../wire";
import { GENERAL } from "../words";

/** What is seldom done with a channel, out of sight on its row until somebody asks for it. */
export function ChannelMore({ channel }: { channel: Extract<Conversation, { kind: "channel" }> }) {
  const [open, setOpen] = useState(false);
  const { id, name } = channel;
  // Every worksite keeps its general channel. The room is kept, so that the rows stay in line.
  if (name === GENERAL) return <span class="channel-more-none" />;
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
        </div>
      )}
    </>
  );
}
