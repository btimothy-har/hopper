---
status: active
areas: [crates/domain, crates/host/src/git, crates/server, crates/store, web]
---

## 132. A worksite's folder changes everywhere in one step

The owner asked for it: "change the path / rename of the worksite - in the event a repo moves or is renamed". The person
moves or renames the repository on the disk themselves, and then says in the settings where it is. Hopper moves no
folder. The name that is shown changes on its own, and restarts nobody.

### The key changes, and it stays the folder

The path of its folder is a worksite's key, in eight tables, in `settings.json` and in addresses of the web app.
Changing the folder writes the new path into all of these tables in one transaction.

**Weighed: keeping the key for ever, with a folder of its own beside it.** It looks cleaner, and would write one row.
But the key would then be a path that is not the worksite's:

- Whatever uses the key as a path, or shows it, would be wrong without an error wherever it was overlooked: the
  checkouts, the commands in a terminal, the titles in the web app, and what is written later.
- The person writes `settings.json` by hand, by the folder they know. An entry under the new folder would count for
  nothing.
- A new repository at the old path could not be added, since its key is taken, or would be taken for the old worksite.

With the key changed, none of this can be written down. What it costs: every table that names a worksite has to be in
one list. A test reads the tables of the store and fails when a column is missing from it. Ids, numbers and the
worksite's `identity` (decision 129) stay, so nothing else points at the folder.

### How Hopper knows that it is the same repository

git keeps a list of its working copies inside the repository, and that list moves along with it. So the new folder is
asked, and nothing that Hopper noted earlier is needed.

| What is found | What it is | What happens |
| --- | --- | --- |
| The new repository lists the worksite's working copies, and none at the old path does | Moved or renamed | Taken, and the working copies are connected to it |
| It is the repository that the worksite is in now | Another folder inside it | Taken. Nothing is to be connected |
| It lists them, and the one at the old path is there and does too | A copy of the folder | Taken as a clone is. The working copies stay with the first one, since repairing would take them away from it |
| It does not list them, and shares a first commit with the one at the old path | A clone | Taken when no Job is open. Otherwise the refusal names the open Jobs: their work is tied to the other repository |
| It shares no first commit with the one at the old path | Another repository | Refused |
| The old path has nothing to compare with, and no working copy says anything | Nobody can know | As a clone, and only once the person says that they are sure |

- **Hopper connects the working copies itself,** by the one line in each that names its repository, and only where that
  repository is not there any more. `git worktree repair` does it for every working copy on the list. In a copied folder
  these are also those of the first repository, which would lose them without a word.
- **A Foreman may be open over a clone.** Its old checkout is of the other repository, so it gets a new one there. The
  old one is not touched, as it may have work in it. Where the old repository is still there, it is cleared away after
  30 days like everything an agent leaves (decision 73). Otherwise the Foreman is told where it is.
- **Refused besides:** the folder of another worksite, also through a link; a folder that is not there; and, with a Job
  open, a working copy that is not where it was. That also covers copies kept inside the repository by the person's
  own setting, which moved with it.
- **A worksite that is a folder inside a repository** is changed to the folder inside the moved one. The working copies
  are those of the whole repository, so the first worksite of it connects the copies of all of them. The others are
  then changed one by one, and find nothing left to connect.
- **An inactive worksite** (decision 131) can get another folder too, since its repository can move as well. It stays
  inactive, and nobody is started.
- **Outside git** there is no list and no history. No Job can be open there, so it is the last row: the person says that
  they are sure.

### A disk that is not there is no renamed folder

From the outside both look alike: the path has nothing. So Hopper concludes nothing from that and changes nothing by
itself. The refusal of a start and the page of the Foreman name both: connect the disk, or change the folder in the
settings if it was moved or renamed.

### What a running agent notices

Its working copy and its conversation stay where they are, but its environment names the old repository, for the record
of the branches it makes. So each agent that runs is restarted once, in its conversation, and the dialog names them
before the yes. Each open agent reads one line from Hopper with the old and the new folder, since its conversation is
full of the old one. One that the person stopped stays stopped, and reads it when it is back. While an agent is being
started, stopped or closed, the change is refused, to be tried again shortly.

An engine that trusts a repository by its path asks the person about the new path, as it does for every new repository.
Hopper does not answer for them: what may run on the machine is theirs to say. The agent shows as waiting for the person
until then, and goes on in its conversation after it.

**Weighed: restarting nobody.** The branches an agent makes from then on would be noted for a repository that is not
there, and never be cleared away.

### Old addresses

The store remembers each former folder with its worksite, in `former_folders`. The web app gets them with the worksites,
and opens an address with a former folder as the same page under the folder of now. So bookmarks, open pages and links
in posts go on working, and nobody's words are rewritten. What a browser remembers by worksite, such as drafts and
folded categories, is taken along there in the same way.

A former folder that is added as a worksite is that one from then on, and old links to it lead there. Only one of the
two can have the address, and the folder that is there now is the one that people mean. An export leaves former folders
behind, since they are folders of the old machine.

### When the server dies in the middle

The order is: connect the working copies, write the settings under the new folder beside the old ones, commit the
store, take the old settings away, restart the agents. The commit decides. It holds the new folder, the former one, the
line for the agents, and for each that runs the note of a Restart (decision 117).

| It dies | What is left | What puts it right |
| --- | --- | --- |
| Before the copies are connected | Nothing was changed | |
| After that | The worksite under its old folder, which is not there. git works in the copies | The person changes the folder again. Connecting twice changes nothing |
| After the settings were written | The same, and entries for a folder that is no worksite, which nothing reads | The same. They are written anew then |
| After the commit | The worksite in its new folder with its settings. Entries under the old one, and agents that run on in the old environment | The next server takes away the entries, by the mark that the former folder has for it, and carries out each Restart |
| While the agents restart | Some have restarted | The next server finishes the others, each once |

**Weighed:** moving the settings in one write. Before the commit, a crash leaves a worksite without its settings. After
it, the same. With both there for a moment, the worksite has them at every point.

What it costs: a repository at the old path that has its entries written by hand before it is added, in the moment
between the commit and the next server, loses them. And a repository on a disk that is not there, of which the person
gives a clone as the new folder, can only be taken on their word.
