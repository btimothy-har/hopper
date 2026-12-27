## 78. Settings can be changed in the browser, but for a command and the way in

The owner asked for a page. `settings.json` stays the one place where settings are, so an editor and the page change the
same thing.

- **The file is read whenever a setting is needed.** So a change counts without a restart, also one made by hand. Only
  `port` and `hosts` are read at the start, and the page says when the file and the running server differ in them. While
  the file cannot be read, what it said last holds, the page says why, and nothing can be changed there.
- **`setup` is shown and not changed.** It runs a command on the machine (decision 43). `port` and `hosts` are not
  changed there either, since a wrong value would lock the person out of the page. The request has no field for them.
- **`copies` can be changed.** It names folders, not commands. Hopper makes its own checkouts in there and removes only
  those, and nobody can name a folder outside the repository in `only`.
- **A change says which file it was made from,** and is refused when the file is another one by now. What the server
  would not start with is refused too, and a new file replaces the old one whole, so a crash leaves one or the other.
- **What a change does not name stays in the file.** The names in it are sorted when the page writes it.
- **Engines are set per worksite, not per Floor.** A Floor belongs to one worksite, and the setting outlives it.
