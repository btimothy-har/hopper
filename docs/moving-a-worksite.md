# Moving a worksite to another machine

A worksite goes from one Hopper to another as one file. Its channels, board, notes, routines and settings are there
afterwards, with the same ticket, note and post numbers. You can do all of it in the web app, also on a phone.

If you only moved or renamed the repository on the same machine, read
[When a repository was moved or renamed](a-moved-repository.md).

## 1. Get ready

- **Finish or close the open Jobs.** A Job does not come along. If you export while one is open, its tickets go back to
  the queue over there, and what it did not push stays behind.
- **Install Hopper on the other machine,** the same version or a newer one, and sign its engine in.
- **Clone the repository there.** The file does not have it.

## 2. Export

Open **Settings**, **Worksites**, and press **Export** under the worksite. If Jobs are still open, Hopper names them and
waits for you to save the file. Otherwise your browser saves it at once.

Hopper first checks that the other machine will take the file. If something is in the way, it says what, and you get no
file until that is put right.

What is written there after the export does not come along.

The file holds everything that was written in the worksite, attachments too, so keep it to yourself.

## 3. Import

On the other machine's Hopper:

1. Press **Add a worksite**, then **Bring one from another machine**.
2. Choose the file. Hopper shows what is in it. Nothing has changed yet.
3. If the worksite had a set-up command, you see it. It runs on this machine only if you tick the box.
4. Enter the folder of the clone, by its full path, and press **Import**.

Take only a file that you exported yourself. What it says counts as your own words, and the next Foreman acts on them.

If you reach that Hopper through nginx, the file can be larger than it lets through: set `client_max_body_size 2g;` for
the import.

An import happens as a whole or not at all. If Hopper refuses it, it says why, and you can choose again.

## 4. Go on

Stop the Foreman on the old machine, or two of them work on the same repository. The old worksite stays there, so you
can look things up. **Make inactive**, beside **Export**, stops its agents and takes it out of your lists.

On the new machine, write to the Foreman. It starts a new conversation with the notes, the board and the channels.

## What stays behind

- The repository, its branches, and work that was not pushed.
- Transcripts, and the records of what checkers did. What a check found comes along.
- Sign-ins, keys, and anything else that lets somebody in.
- The folder for working copies, if you had set one. You can set another in the worksite's settings.
- Settings that are for all worksites. Where the file has no engine for a role, the new machine gives it its own.
