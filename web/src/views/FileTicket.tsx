import { api, queries, ticketsMoved, useQuery } from "../data";
import { useDraftFields } from "../drafts";
import { folderNow } from "../former";
import { BOARD, go, hrefTo } from "../route";
import { Failure, Field, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { WorksiteKey, WorksitesResponse } from "../wire";
import { readLabels, readNumbers } from "../words";
import { readParent, TicketFields } from "./ticket-fields";

const EMPTY = { worksite: "", title: "", body: "", labels: "", waits: "", parent: "" };

export function FileTicketView({ worksite }: { worksite: WorksiteKey | null }) {
  const worksites = useQuery(queries.worksites());
  return (
    <Page title="File a ticket" back={hrefTo({ ...BOARD, worksite })}>
      <Loaded answer={worksites}>{(held) => <Form worksites={held} from={worksite} />}</Loaded>
    </Page>
  );
}

function Form({
  worksites: all,
  from,
}: {
  worksites: WorksitesResponse;
  from: WorksiteKey | null;
}) {
  const { worksites } = all;
  const draft = useDraftFields("ticket", EMPTY);
  const { fields, change } = draft;
  const known = (key: string | null) =>
    worksites.find((worksite) => key && worksite.key === folderNow(all, key))?.key;
  const worksite = known(fields.worksite) ?? known(from) ?? worksites[0]?.key ?? "";

  const filing = useSending(async () => {
    const ticket = {
      worksite,
      title: fields.title,
      body: fields.body,
      labels: readLabels(fields.labels),
      waits_for: readNumbers(fields.waits),
      parent: readParent(fields.parent),
    };
    const { number } = await api.fileTicket({ ...ticket, key: draft.takeKey({ worksite }) });
    draft.clear();
    ticketsMoved(worksite);
    go({ view: "ticket", worksite, number });
  });

  return (
    <form
      class="form"
      onSubmit={(event) => {
        event.preventDefault();
        void filing.send();
      }}
    >
      <Field label="Worksite">
        <select
          value={worksite}
          onChange={(event) => change({ worksite: event.currentTarget.value })}
        >
          {worksites.map((one) => (
            <option key={one.key} value={one.key}>
              {one.label}
            </option>
          ))}
        </select>
      </Field>
      <TicketFields fields={fields} change={change} />
      <Failure message={filing.failure} />
      <div class="buttons">
        <button type="submit" class="button strong" disabled={filing.sending}>
          File it
        </button>
      </div>
    </form>
  );
}
