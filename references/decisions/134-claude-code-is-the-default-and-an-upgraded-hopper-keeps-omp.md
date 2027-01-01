---
status: active
areas: [crates/server, crates/store, crates/hopper, web]
amends: [74]
---

## 134. Claude Code is the default, and each worksite keeps the engines it was added with

The owner: "for 0.6, switch the default to claude-code", and then: "i dont think we should ever store a “blank” type
engine. when the worksite is created whatever the current default gets loaded and saved". This changes decision 74,
where the default could not move and a role with no engine took one from elsewhere.

- **A new Hopper has Claude Code** for all three roles.
- **Every role has an engine saved:** in `engines` from the first start on, and in `worksite_engines` for a worksite
  from the moment it is added, as a copy of what is set for all then. What the file already says of that folder stays.
- **The setting for all counts for worksites added after it is changed.** One that exists keeps its own until the person
  changes it there. Models and efforts are as before: what a worksite leaves out comes from what is set for all.
- **An upgrade writes down what runs:** at its first start, for each worksite and role and for all, which is omp where
  nobody chose. Without that an upgrade would move somebody's agents to another program, another account and another
  bill, or to one that is not installed.
- **The store says which Hopper needs that.** The migration that brought the change marks a store that holds a key,
  which every server has written at its start, or that was restored, which takes the key out and notes where the change
  feed was cut. A new store has neither while it is brought up, also when that was cut off part of the way. The mark
  goes when the settings say it all, so a start that dies in between is done again by the next.
- **Not asked of the sessions in the store,** since a Hopper that was installed and never used has none. **Not written
  at the upgrade,** since a build from source has no upgrade. **No new field in `settings.json`,** which an older
  release would refuse after a way back.
- **Kept in `settings.json`,** where the page, the export and the person who edits by hand already find them. Weighed:
  the store, which would have them in one transaction with the worksite. A worksite's entry is written before the
  worksite is committed instead (decision 129's order).
- **An import takes the engines in the file,** and what is set for all there for a role that the file lacks.
- **Somebody who takes an entry out by hand** still has a Hopper that starts: it is read as what is set for all.
- **Sessions from before engines had names get omp,** which ran them, and not the default of today.
- **Cost:** while `settings.json` cannot be written, a start that has an engine to save fails, and so does adding a
  worksite. Both say what to add by hand. A file that lacks nothing starts as before.
