import { useState } from "preact/hooks";
import { saveSettings } from "../data";
import { ActionButton, Failure, Field, FormDialog, useSending } from "../ui/Dialog";
import type { SettingsResponse } from "../wire";

/** The names of this machine itself, as a browser writes them in an address. They count without being listed. */
const OWN = ["localhost", "127.0.0.1", "[::1]"];

const plain = (name: string) => name.replace(/\.+$/, "").toLowerCase();

/** The names besides its own that Hopper answers to. Each change counts at once. */
export function Names({
  settings,
  locked,
  onSaved,
}: {
  settings: SettingsResponse;
  locked: boolean;
  /** With the versions of the file before and after. */
  onSaved: (from: string, to: string) => void;
}) {
  const [name, setName] = useState("");
  /** The one that this browser is on, while the person is asked whether to take it away. */
  const [leaving, setLeaving] = useState<string | null>(null);

  const change = async (hosts: string[]) => {
    onSaved(settings.version, await saveSettings({ version: settings.version, hosts }));
  };
  const without = (gone: string) => settings.hosts.filter((one) => one !== gone);
  const adding = useSending(async () => {
    const added = name.trim();
    if (!added) return;
    if (!settings.hosts.some((one) => plain(one) === plain(added))) {
      await change([...settings.hosts, added]);
    }
    setName("");
  });
  const takeAway = async (gone: string) => {
    const here = plain(location.hostname);
    const stays = without(gone).some((one) => plain(one) === here);
    if (plain(gone) === here && !OWN.includes(here) && !stays) setLeaving(gone);
    else await change(without(gone));
  };

  return (
    <div class="settings">
      <section class="settings-group" aria-labelledby="settings-names">
        <h2 id="settings-names">Names</h2>
        <p>
          Hopper answers to <code>localhost</code> and the loopback addresses. Add the name that
          something in front of it, such as a tailnet or a domain, reaches it under. A change counts
          at once.
        </p>
        {settings.hosts.length === 0 ? (
          <p class="quiet">No other names yet.</p>
        ) : (
          <ul class="settings-names">
            {settings.hosts.map((one) => (
              <li key={one}>
                <span>{one}</span>
                {locked ? null : (
                  <ActionButton
                    name="Take away"
                    label={`Take away ${one}`}
                    action={() => takeAway(one)}
                  />
                )}
              </li>
            ))}
          </ul>
        )}
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void adding.send();
          }}
        >
          <Field label="Another name" hint="The name alone, such as box.example.net.">
            <input
              value={name}
              disabled={locked}
              inputMode="url"
              autocomplete="off"
              autocapitalize="off"
              spellcheck={false}
              onInput={(event) => setName(event.currentTarget.value)}
            />
          </Field>
          <Failure message={adding.failure} />
          <button type="submit" class="button" disabled={locked || adding.sending}>
            Add
          </button>
        </form>
      </section>
      {leaving !== null && (
        <FormDialog
          title={`Take away ${leaving}?`}
          submit="Take it away"
          onClose={() => setLeaving(null)}
          onSubmit={() => change(without(leaving))}
        >
          <p>
            This browser reaches Hopper under this name. Without it you are locked out here: this
            page stops loading. To get back, run <code>hopper link {location.origin}</code> on the
            machine that Hopper runs on, or add the name again from a browser that still gets in.
          </p>
        </FormDialog>
      )}
    </div>
  );
}
