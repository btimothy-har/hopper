# Decisions

A decision is a choice about how Hopper behaves or is built that had a real alternative, that the code does not explain
by itself, and that somebody would undo or propose again without knowing the reason. Its file says what was chosen, what
else was weighed, why, and what it costs.

Not a decision, and where it goes instead:

- **A rule for working here:** in `AGENTS.md`.
- **How something works:** the code says it first, with a comment where it is hard to see, and `references/` has its
  core elements.
- **What a word or a name means:** in the [glossary](../glossary.md).
- **The record of a trial:** with what it supports, which can be a decision.
- **What is not settled:** in no file here. The decision says what holds now.

There is one file for each. Read the ones for the folders you work in, in the index below. Code and docs name a decision
by its number, and no number is used twice.

**A number without a file** was never used, or its file did not meet this and was removed once its words were where they
belong. Nothing is missing, and the history has the old text. A decision that was replaced or reversed is not removed:
its file stays as `superseded` or `retired`, so that nobody proposes it again without a new reason.

## What a status tells you

- **`active`:** in force. Follow it, or say why it should change first. One with `amended_by` still holds, but for what
  the later one changed, so read that one too.
- **`superseded`:** another one took its place, named in `superseded_by`. Do not follow it, and do not propose it again
  without a new reason.
- **`retired`:** reversed with nothing in its place. Do not follow it, and do not propose it again without a new reason.

## The front matter

```yaml
---
status: active
areas: [crates/host/src/git]  # the folders that the decision binds
supersedes: [61]              # this one replaced these as a whole
superseded_by: 105            # only on a superseded one
amends: [99]                  # takes back or changes a part of these
amended_by: [105]
---
```

`status` is always there. A field with nothing to say is left out. Links go both ways. A decision that binds the whole
repository has no `areas`.

## Writing one

1. Take the number after the highest one, and fill no gap that a removed file left. The file is
   `NNN-short-title.md`, the number padded to three digits.
2. Start with the front matter, then `## N. Title`, then what was settled and why, in short.
3. Run `node scripts/decisions.mjs`, which writes the index. `make decisions` says what is wrong.

A change to what a decision says goes into its own file, when it is the same decision said better or brought up to
date. When a choice is reversed, the old file keeps its words:

- **Superseding:** write the new one with `supersedes`, and give the old one `status: superseded` and `superseded_by`.
- **Changing a part:** give the new one `amends` and the old one `amended_by`. The old one stays `active`.
- **Retiring:** give it `status: retired`, and one line under the front matter that says why and when.

## Index

<!-- index:start -->

## Active, by area

### .github/workflows

- 124. [The engines' tests inform a pull request and do not block it](124-the-engines-tests-inform-a-pull-request.md)

### agents

- 28. [An adapter asks, and is never called](028-an-adapter-asks-and-is-never-called.md)
- 29. [A post is known by a mark in its text](029-a-post-is-known-by-a-mark-in-its-text.md)
- 47. [A Foreman's prompt keeps it from changing files, and a guard keeps an Operator in its copy](047-a-foremans-prompt-keeps-it-from-changing-files-and-a-guard.md)
- 60. [What a person types at a terminal stays there](060-what-a-person-types-at-a-terminal-stays-there.md)
- 68. [A Foreman's subagents may change files, each in a copy of its own](068-a-foremans-subagents-may-change-files-each-in-a-copy.md)
- 81. [A check keeps which model it used, and how much](081-a-check-keeps-which-model-it-used-and-how-much.md)
- 82. [The person sets a model and an effort for each role, and a Job has a level](082-the-person-sets-a-model-and-an-effort-for-each-role.md)
- 83. [Claude Code is in the binary, and works only where the settings name it](083-claude-code-is-in-the-binary-and-works-only-where.md)
- 89. [Every agent is reminded of the same code rules](089-every-agent-is-reminded-of-the-same-code-rules.md)
- 90. [Agents get three skills and a devil's advocate](090-agents-get-three-skills-and-a-devils-advocate.md)
- 94. [A Foreman has a prompt of its own, in the place of the engine's](094-a-foreman-has-a-prompt-of-its-own-in-the-place.md)
- 102. [Nothing that an agent says is posted for it](102-nothing-that-an-agent-says-is-posted-for-it.md)
- 108. [What a Checker did is kept for 30 days, with keys hidden](108-what-a-checker-did-is-kept-for-30-days-with-keys-hidden.md)
- 115. [Hopper's agents load no MCP servers and no omp extensions](115-hoppers-agents-load-no-mcp-servers-and-no-omp-extensions.md)
- 118. [A step's check runs inside `end_step`](118-a-steps-check-runs-inside-end-step.md)
- 125. [Nothing refuses or remarks on where an agent changes a file](125-nothing-refuses-or-remarks-on-where-an-agent-changes.md)

### agents/claude-code

- 77. [How Claude Code runs as an engine](077-how-claude-code-runs-as-an-engine.md)
- 80. [A Claude Code agent works without the person's plugins, and with a fixed list of tools](080-a-claude-code-agent-works-without-the-persons-plugins.md)
- 133. [Claude Code asks anew about Hopper's tools when a conversation goes on](133-claude-code-asks-anew-about-hoppers-tools-when-a-conversation-goes-on.md)

### agents/omp

- 30. [The adapter answers approvals, and the person's refusals stand](030-the-adapter-answers-approvals-and-the-persons-refusals-stand.md)
- 64. [After a compaction the server says where an agent stands](064-after-a-compaction-the-server-says-where-an-agent-stands.md)

### crates/domain

- 1. [Rules are pure functions](001-rules-are-pure-functions.md)
- 2. [Callers name the action, not the state they expect](002-callers-name-the-action-not-the-state-they-expect.md)
- 3. [The queue is one list](003-the-queue-is-one-list.md)
- 4. [Undoing an assignment checks the assignment, nothing else](004-undoing-an-assignment-checks-the-assignment-nothing-else.md)
- 5. [Notes are not ticket updates](005-notes-are-not-ticket-updates.md)
- 32. [Two agents cannot remind each other for ever](032-two-agents-cannot-remind-each-other-for-ever.md)
- 38. [A worksite has one open Floor](038-a-worksite-has-one-open-floor.md)
- 40. [An agent that stops keeps its tickets until it is closed](040-an-agent-that-stops-keeps-its-tickets-until-it-is-closed.md)
- 49. [A Blueprint is one value, and every change makes a new one](049-a-blueprint-is-one-value-and-every-change-makes-a-new-one.md)
- 50. [Only a report ends a step as passed](050-only-a-report-ends-a-step-as-passed.md)
- 51. [A blueprint is changed as a whole list](051-a-blueprint-is-changed-as-a-whole-list.md)
- 54. [A blueprint's tickets are finished after the blueprint](054-a-blueprints-tickets-are-finished-after-the-blueprint.md)
- 61. [A Foreman hears of an Operator that does not go on](061-a-foreman-hears-of-an-operator-that-does-not-go-on.md)
- 64. [After a compaction the server says where an agent stands](064-after-a-compaction-the-server-says-where-an-agent-stands.md)
- 72. [A finding says whether the Checker saw the fault](072-a-finding-says-whether-the-checker-saw-the-fault.md)
- 81. [A check keeps which model it used, and how much](081-a-check-keeps-which-model-it-used-and-how-much.md)
- 88. [A file with a post is kept beside the store, and an agent opens it by its path](088-a-file-with-a-post-is-kept-beside-the-store-and-an-agent.md)
- 91. [Older posts of a channel are folded into one running summary](091-older-posts-of-a-channel-are-folded-into-one-running-summary.md)
- 93. [An Operator starts with a message, not with a prompt](093-an-operator-starts-with-a-message-not-with-a-prompt.md)
- 96. [A Checker answers for every criterion, and makes no suggestions](096-a-checker-answers-for-every-criterion-and-makes.md)
- 98. [A code of six digits signs a browser in where a link cannot reach it](098-a-code-of-six-digits-signs-a-browser-in-where-a-link-cannot.md)
- 106. [A later look checks only what did not hold](106-a-later-look-checks-only-what-did-not-hold.md)
- 108. [What a Checker did is kept for 30 days, with keys hidden](108-what-a-checker-did-is-kept-for-30-days-with-keys-hidden.md)
- 110. [Claiming a ticket that is assigned to another Job](110-claiming-a-ticket-that-is-assigned-to-another-job.md)
- 111. [A person releasing what an agent holds](111-a-person-releasing-what-an-agent-holds.md)
- 117. [Stop ends the agent's program, and only the person undoes it](117-stop-ends-the-agents-program-and-only-the-person-undoes-it.md)
- 118. [A step's check runs inside `end_step`](118-a-steps-check-runs-inside-end-step.md)
- 127. [The summary on top of a channel is a paragraph or two about now](127-the-summary-on-top-of-a-channel-is-a-paragraph-about-now.md)
- 128. [A routine is a message of Hopper's at a time on the person's clock](128-a-routine-is-a-message-of-hoppers-at-a-time-on-the.md)
- 131. [A worksite is made inactive, and never deleted](131-a-worksite-is-made-inactive-and-never-deleted.md)
- 132. [A worksite's folder changes everywhere in one step](132-a-worksites-folder-changes-everywhere-in-one-step.md)
- 135. [A channel says what belongs in it, and a Foreman asks which there are](135-a-channel-says-what-belongs-in-it.md)
- 136. [A walkthrough is kept whole in the store, pictures too, and never changes](136-a-walkthrough-is-kept-whole-in-the-store.md)
- 138. [Agents have four tools and a skill for walkthroughs, and decide themselves when to make one](138-agents-have-four-tools-and-a-skill-for-walkthroughs.md)
- 139. [A walkthrough shows work in progress, or a change that its maker names by commits](139-a-walkthrough-names-its-change-by-commits.md)
- 140. [A text that needs the person's review waits in the outbox, and is never sent twice by itself](140-a-text-waits-in-the-outbox-until-the-person-approves-it.md)
- 141. [A Foreman whose program crashed is started again, for as long as it takes, and told](141-a-foreman-whose-program-crashed-is-started-again-and-told.md)

### crates/domain/src/tickets

- 125. [Nothing refuses or remarks on where an agent changes a file](125-nothing-refuses-or-remarks-on-where-an-agent-changes.md)

### crates/engine

- 28. [An adapter asks, and is never called](028-an-adapter-asks-and-is-never-called.md)
- 29. [A post is known by a mark in its text](029-a-post-is-known-by-a-mark-in-its-text.md)
- 34. [A mention is an agent's id and never its name](034-a-mention-is-an-agents-id-and-never-its-name.md)
- 35. [A tool call has the session and its own id as its key](035-a-tool-call-has-the-session-and-its-own-id-as-its-key.md)
- 51. [A blueprint is changed as a whole list](051-a-blueprint-is-changed-as-a-whole-list.md)
- 63. [What a rule can say where it is needed stays out of the prompts](063-what-a-rule-can-say-where-it-is-needed-stays-out.md)
- 72. [A finding says whether the Checker saw the fault](072-a-finding-says-whether-the-checker-saw-the-fault.md)
- 74. [A server can hold several engines, and an agent stays with the one it began on](074-a-server-can-hold-several-engines-and-an-agent-stays.md)
- 82. [The person sets a model and an effort for each role, and a Job has a level](082-the-person-sets-a-model-and-an-effort-for-each-role.md)
- 86. [A question is a post](086-a-question-is-a-post.md)
- 93. [An Operator starts with a message, not with a prompt](093-an-operator-starts-with-a-message-not-with-a-prompt.md)
- 95. [A Foreman reaches an Operator with a message, and never cuts it off](095-a-foreman-reaches-an-operator-with-a-message-and-never-cuts.md)
- 96. [A Checker answers for every criterion, and makes no suggestions](096-a-checker-answers-for-every-criterion-and-makes.md)
- 107. [What agents are told says where to put something, and explains no plumbing](107-what-agents-are-told-says-where-to-put-something.md)
- 117. [Stop ends the agent's program, and only the person undoes it](117-stop-ends-the-agents-program-and-only-the-person-undoes-it.md)
- 125. [Nothing refuses or remarks on where an agent changes a file](125-nothing-refuses-or-remarks-on-where-an-agent-changes.md)
- 128. [A routine is a message of Hopper's at a time on the person's clock](128-a-routine-is-a-message-of-hoppers-at-a-time-on-the.md)
- 130. [Agents get the file of a conversation, and no search inside Hopper](130-agents-get-the-file-of-a-conversation-and-no-search.md)
- 135. [A channel says what belongs in it, and a Foreman asks which there are](135-a-channel-says-what-belongs-in-it.md)
- 138. [Agents have four tools and a skill for walkthroughs, and decide themselves when to make one](138-agents-have-four-tools-and-a-skill-for-walkthroughs.md)
- 140. [A text that needs the person's review waits in the outbox, and is never sent twice by itself](140-a-text-waits-in-the-outbox-until-the-person-approves-it.md)

### crates/engine/prompts

- 47. [A Foreman's prompt keeps it from changing files, and a guard keeps an Operator in its copy](047-a-foremans-prompt-keeps-it-from-changing-files-and-a-guard.md)
- 71. [The Foreman or the person merges, and the Foreman needs no yes](071-the-foreman-or-the-person-merges-and-the-foreman-needs.md)
- 84. [The Foreman carries what the web app does not show](084-the-foreman-carries-what-the-web-app-does-not-show.md)
- 94. [A Foreman has a prompt of its own, in the place of the engine's](094-a-foreman-has-a-prompt-of-its-own-in-the-place.md)
- 101. [Every essential update for the person is in a channel, wherever the talk was](101-every-essential-update-for-the-person-is-in-a-channel.md)

### crates/engine/rules

- 89. [Every agent is reminded of the same code rules](089-every-agent-is-reminded-of-the-same-code-rules.md)

### crates/engine/skills

- 71. [The Foreman or the person merges, and the Foreman needs no yes](071-the-foreman-or-the-person-merges-and-the-foreman-needs.md)
- 90. [Agents get three skills and a devil's advocate](090-agents-get-three-skills-and-a-devils-advocate.md)

### crates/engine/subagents

- 90. [Agents get three skills and a devil's advocate](090-agents-get-three-skills-and-a-devils-advocate.md)

### crates/hopper

- 55. [The new version installs itself, and an install over an old one is the upgrade](055-the-new-version-installs-itself-and-an-install-over-an-old.md)
- 56. [Uninstalling asks the terminals about agents, not the server](056-uninstalling-asks-the-terminals-about-agents-not-the-server.md)
- 62. [`hopper open` is the one way in, and what it shows is a view](062-hopper-open-is-the-one-way-in-and-what-it-shows-is-a-view.md)
- 83. [Claude Code is in the binary, and works only where the settings name it](083-claude-code-is-in-the-binary-and-works-only-where.md)
- 98. [A code of six digits signs a browser in where a link cannot reach it](098-a-code-of-six-digits-signs-a-browser-in-where-a-link-cannot.md)
- 126. [The install on Linux turns lingering on, and uninstall leaves it on](126-the-install-on-linux-turns-lingering-on-and-uninstall.md)
- 131. [A worksite is made inactive, and never deleted](131-a-worksite-is-made-inactive-and-never-deleted.md)
- 134. [Claude Code is the default, and each worksite keeps the engines it was added with](134-claude-code-is-the-default-and-an-upgraded-hopper-keeps-omp.md)

### crates/host

- 18. [Every engine starts through a launcher](018-every-engine-starts-through-a-launcher.md)
- 57. [The server starts Herdr's core when none runs, and never stops or restarts one](057-the-server-starts-herdrs-core-when-none-runs-and-never-stops.md)
- 104. [An agent's environment is handed to its launcher, and Herdr's core never gets it](104-an-agents-environment-is-handed-to-its-launcher-and-herdrs.md)
- 109. [The server starts one program at a time](109-the-server-starts-one-program-at-a-time.md)
- 119. [A leash starts before its program](119-a-leash-starts-before-its-program.md)
- 128. [A routine is a message of Hopper's at a time on the person's clock](128-a-routine-is-a-message-of-hoppers-at-a-time-on-the.md)
- 136. [A walkthrough is kept whole in the store, pictures too, and never changes](136-a-walkthrough-is-kept-whole-in-the-store.md)
- 139. [A walkthrough shows work in progress, or a change that its maker names by commits](139-a-walkthrough-names-its-change-by-commits.md)

### crates/host/rig

- 120. [Nothing builds while tests run side by side](120-nothing-builds-while-tests-run-side-by-side.md)

### crates/host/src

- 126. [The install on Linux turns lingering on, and uninstall leaves it on](126-the-install-on-linux-turns-lingering-on-and-uninstall.md)

### crates/host/src/git

- 31. [A working copy gets its branch last](031-a-working-copy-gets-its-branch-last.md)
- 43. [Set-up commands for working copies are in `settings.json`](043-set-up-commands-for-working-copies-are-in-settings-json.md)
- 53. [A checker gets no credential](053-a-checker-gets-no-credential.md)
- 58. [Work in a repository inside a working copy is committed there](058-work-in-a-repository-inside-a-working-copy-is-committed.md)
- 69. [A Foreman has a checkout of its own](069-a-foreman-has-a-checkout-of-its-own.md)
- 70. [The server keeps a Foreman's checkout current between turns](070-the-server-keeps-a-foremans-checkout-current-between-turns.md)
- 73. [What agents leave in a repository goes 30 days after somebody last used it](073-what-agents-leave-in-a-repository-goes-30-days-after.md)
- 76. [A worksite can say where its checkouts go, and which folders are in them](076-a-worksite-can-say-where-its-checkouts-go-and-which-folders.md)
- 117. [Stop ends the agent's program, and only the person undoes it](117-stop-ends-the-agents-program-and-only-the-person-undoes-it.md)
- 132. [A worksite's folder changes everywhere in one step](132-a-worksites-folder-changes-everywhere-in-one-step.md)

### crates/host/src/terminals

- 17. [A session is found by its own id, in the core, every time](017-a-session-is-found-by-its-own-id-in-the-core-every-time.md)
- 62. [`hopper open` is the one way in, and what it shows is a view](062-hopper-open-is-the-one-way-in-and-what-it-shows-is-a-view.md)
- 75. [How an agent is comes from Herdr, and a Job is open until it is closed](075-how-an-agent-is-comes-from-herdr-and-a-job-is-open-until.md)
- 117. [Stop ends the agent's program, and only the person undoes it](117-stop-ends-the-agents-program-and-only-the-person-undoes-it.md)

### crates/protocol

- 2. [Callers name the action, not the state they expect](002-callers-name-the-action-not-the-state-they-expect.md)
- 6. [Who someone is travels as fields](006-who-someone-is-travels-as-fields.md)
- 9. [A write can be sent twice](009-a-write-can-be-sent-twice.md)
- 10. [The TypeScript shapes are written by hand and checked by examples](010-the-typescript-shapes-are-written-by-hand-and-checked-by.md)
- 11. [The live feed always says where it stands first](011-the-live-feed-always-says-where-it-stands-first.md)
- 34. [A mention is an agent's id and never its name](034-a-mention-is-an-agents-id-and-never-its-name.md)
- 127. [The summary on top of a channel is a paragraph or two about now](127-the-summary-on-top-of-a-channel-is-a-paragraph-about-now.md)
- 135. [A channel says what belongs in it, and a Foreman asks which there are](135-a-channel-says-what-belongs-in-it.md)
- 136. [A walkthrough is kept whole in the store, pictures too, and never changes](136-a-walkthrough-is-kept-whole-in-the-store.md)
- 140. [A text that needs the person's review waits in the outbox, and is never sent twice by itself](140-a-text-waits-in-the-outbox-until-the-person-approves-it.md)

### crates/server

- 11. [The live feed always says where it stands first](011-the-live-feed-always-says-where-it-stands-first.md)
- 17. [A session is found by its own id, in the core, every time](017-a-session-is-found-by-its-own-id-in-the-core-every-time.md)
- 21. [A new key locks everybody out](021-a-new-key-locks-everybody-out.md)
- 24. [The server listens on this machine alone](024-the-server-listens-on-this-machine-alone.md)
- 25. [A setting nobody knows stops the start](025-a-setting-nobody-knows-stops-the-start.md)
- 26. [The request log holds no query, header or body](026-the-request-log-holds-no-query-header-or-body.md)
- 27. [Backups are made at the start and looked at every hour](027-backups-are-made-at-the-start-and-looked-at-every-hour.md)
- 28. [An adapter asks, and is never called](028-an-adapter-asks-and-is-never-called.md)
- 29. [A post is known by a mark in its text](029-a-post-is-known-by-a-mark-in-its-text.md)
- 32. [Two agents cannot remind each other for ever](032-two-agents-cannot-remind-each-other-for-ever.md)
- 33. [A mark that nobody knows is passed over](033-a-mark-that-nobody-knows-is-passed-over.md)
- 35. [A tool call has the session and its own id as its key](035-a-tool-call-has-the-session-and-its-own-id-as-its-key.md)
- 39. [An agent is there before it runs](039-an-agent-is-there-before-it-runs.md)
- 40. [An agent that stops keeps its tickets until it is closed](040-an-agent-that-stops-keeps-its-tickets-until-it-is-closed.md)
- 42. [An agent whose terminal was lost goes on by itself](042-an-agent-whose-terminal-was-lost-goes-on-by-itself.md)
- 43. [Set-up commands for working copies are in `settings.json`](043-set-up-commands-for-working-copies-are-in-settings-json.md)
- 45. [A Foreman hears of everything in the tickets of its worksite](045-a-foreman-hears-of-everything-in-the-tickets-of-its-worksite.md)
- 46. [Tool calls that start or end programs wait for each other](046-tool-calls-that-start-or-end-programs-wait-for-each-other.md)
- 50. [Only a report ends a step as passed](050-only-a-report-ends-a-step-as-passed.md)
- 53. [A checker gets no credential](053-a-checker-gets-no-credential.md)
- 57. [The server starts Herdr's core when none runs, and never stops or restarts one](057-the-server-starts-herdrs-core-when-none-runs-and-never-stops.md)
- 59. [A Foreman is told how many updates wait, and reads them when that suits it](059-a-foreman-is-told-how-many-updates-wait-and-reads-them-when.md)
- 60. [What a person types at a terminal stays there](060-what-a-person-types-at-a-terminal-stays-there.md)
- 61. [A Foreman hears of an Operator that does not go on](061-a-foreman-hears-of-an-operator-that-does-not-go-on.md)
- 63. [What a rule can say where it is needed stays out of the prompts](063-what-a-rule-can-say-where-it-is-needed-stays-out.md)
- 64. [After a compaction the server says where an agent stands](064-after-a-compaction-the-server-says-where-an-agent-stands.md)
- 66. [The terminal is the direct line to an agent](066-the-terminal-is-the-direct-line-to-an-agent.md)
- 67. [A post in a channel waits its turn, and stays open until it is answered](067-a-post-in-a-channel-waits-its-turn-and-stays-open-until.md)
- 69. [A Foreman has a checkout of its own](069-a-foreman-has-a-checkout-of-its-own.md)
- 70. [The server keeps a Foreman's checkout current between turns](070-the-server-keeps-a-foremans-checkout-current-between-turns.md)
- 73. [What agents leave in a repository goes 30 days after somebody last used it](073-what-agents-leave-in-a-repository-goes-30-days-after.md)
- 74. [A server can hold several engines, and an agent stays with the one it began on](074-a-server-can-hold-several-engines-and-an-agent-stays.md)
- 75. [How an agent is comes from Herdr, and a Job is open until it is closed](075-how-an-agent-is-comes-from-herdr-and-a-job-is-open-until.md)
- 76. [A worksite can say where its checkouts go, and which folders are in them](076-a-worksite-can-say-where-its-checkouts-go-and-which-folders.md)
- 78. [Settings can be changed in the browser, but for the way in](078-settings-can-be-changed-in-the-browser-but-for-the-way-in.md)
- 81. [A check keeps which model it used, and how much](081-a-check-keeps-which-model-it-used-and-how-much.md)
- 82. [The person sets a model and an effort for each role, and a Job has a level](082-the-person-sets-a-model-and-an-effort-for-each-role.md)
- 84. [The Foreman carries what the web app does not show](084-the-foreman-carries-what-the-web-app-does-not-show.md)
- 86. [A question is a post](086-a-question-is-a-post.md)
- 88. [A file with a post is kept beside the store, and an agent opens it by its path](088-a-file-with-a-post-is-kept-beside-the-store-and-an-agent.md)
- 91. [Older posts of a channel are folded into one running summary](091-older-posts-of-a-channel-are-folded-into-one-running-summary.md)
- 93. [An Operator starts with a message, not with a prompt](093-an-operator-starts-with-a-message-not-with-a-prompt.md)
- 95. [A Foreman reaches an Operator with a message, and never cuts it off](095-a-foreman-reaches-an-operator-with-a-message-and-never-cuts.md)
- 98. [A code of six digits signs a browser in where a link cannot reach it](098-a-code-of-six-digits-signs-a-browser-in-where-a-link-cannot.md)
- 99. [Each level of a Job has a model of its own, and a summary has the Foreman's](099-each-level-of-a-job-has-a-model-of-its-own-and-a-summary.md)
- 102. [Nothing that an agent says is posted for it](102-nothing-that-an-agent-says-is-posted-for-it.md)
- 104. [An agent's environment is handed to its launcher, and Herdr's core never gets it](104-an-agents-environment-is-handed-to-its-launcher-and-herdrs.md)
- 105. [A level of a Job without a model takes Default's](105-a-level-of-a-job-without-a-model-takes-defaults.md)
- 108. [What a Checker did is kept for 30 days, with keys hidden](108-what-a-checker-did-is-kept-for-30-days-with-keys-hidden.md)
- 109. [The server starts one program at a time](109-the-server-starts-one-program-at-a-time.md)
- 117. [Stop ends the agent's program, and only the person undoes it](117-stop-ends-the-agents-program-and-only-the-person-undoes-it.md)
- 118. [A step's check runs inside `end_step`](118-a-steps-check-runs-inside-end-step.md)
- 125. [Nothing refuses or remarks on where an agent changes a file](125-nothing-refuses-or-remarks-on-where-an-agent-changes.md)
- 127. [The summary on top of a channel is a paragraph or two about now](127-the-summary-on-top-of-a-channel-is-a-paragraph-about-now.md)
- 128. [A routine is a message of Hopper's at a time on the person's clock](128-a-routine-is-a-message-of-hoppers-at-a-time-on-the.md)
- 129. [A worksite moves to another machine as one file](129-a-worksite-moves-as-one-file.md)
- 130. [Agents get the file of a conversation, and no search inside Hopper](130-agents-get-the-file-of-a-conversation-and-no-search.md)
- 131. [A worksite is made inactive, and never deleted](131-a-worksite-is-made-inactive-and-never-deleted.md)
- 132. [A worksite's folder changes everywhere in one step](132-a-worksites-folder-changes-everywhere-in-one-step.md)
- 134. [Claude Code is the default, and each worksite keeps the engines it was added with](134-claude-code-is-the-default-and-an-upgraded-hopper-keeps-omp.md)
- 135. [A channel says what belongs in it, and a Foreman asks which there are](135-a-channel-says-what-belongs-in-it.md)
- 136. [A walkthrough is kept whole in the store, pictures too, and never changes](136-a-walkthrough-is-kept-whole-in-the-store.md)
- 137. [What an agent made is shown closed off from Hopper, and walkthroughs have a section of their own](137-what-an-agent-made-is-shown-closed-off.md)
- 138. [Agents have four tools and a skill for walkthroughs, and decide themselves when to make one](138-agents-have-four-tools-and-a-skill-for-walkthroughs.md)
- 139. [A walkthrough shows work in progress, or a change that its maker names by commits](139-a-walkthrough-names-its-change-by-commits.md)
- 140. [A text that needs the person's review waits in the outbox, and is never sent twice by itself](140-a-text-waits-in-the-outbox-until-the-person-approves-it.md)
- 141. [A Foreman whose program crashed is started again, for as long as it takes, and told](141-a-foreman-whose-program-crashed-is-started-again-and-told.md)

### crates/store

- 3. [The queue is one list](003-the-queue-is-one-list.md)
- 4. [Undoing an assignment checks the assignment, nothing else](004-undoing-an-assignment-checks-the-assignment-nothing-else.md)
- 5. [Notes are not ticket updates](005-notes-are-not-ticket-updates.md)
- 9. [A write can be sent twice](009-a-write-can-be-sent-twice.md)
- 20. [A restore starts the change feed at the time of day](020-a-restore-starts-the-change-feed-at-the-time-of-day.md)
- 21. [A new key locks everybody out](021-a-new-key-locks-everybody-out.md)
- 27. [Backups are made at the start and looked at every hour](027-backups-are-made-at-the-start-and-looked-at-every-hour.md)
- 33. [A mark that nobody knows is passed over](033-a-mark-that-nobody-knows-is-passed-over.md)
- 35. [A tool call has the session and its own id as its key](035-a-tool-call-has-the-session-and-its-own-id-as-its-key.md)
- 38. [A worksite has one open Floor](038-a-worksite-has-one-open-floor.md)
- 49. [A Blueprint is one value, and every change makes a new one](049-a-blueprint-is-one-value-and-every-change-makes-a-new-one.md)
- 67. [A post in a channel waits its turn, and stays open until it is answered](067-a-post-in-a-channel-waits-its-turn-and-stays-open-until.md)
- 88. [A file with a post is kept beside the store, and an agent opens it by its path](088-a-file-with-a-post-is-kept-beside-the-store-and-an-agent.md)
- 91. [Older posts of a channel are folded into one running summary](091-older-posts-of-a-channel-are-folded-into-one-running-summary.md)
- 117. [Stop ends the agent's program, and only the person undoes it](117-stop-ends-the-agents-program-and-only-the-person-undoes-it.md)
- 118. [A step's check runs inside `end_step`](118-a-steps-check-runs-inside-end-step.md)
- 127. [The summary on top of a channel is a paragraph or two about now](127-the-summary-on-top-of-a-channel-is-a-paragraph-about-now.md)
- 128. [A routine is a message of Hopper's at a time on the person's clock](128-a-routine-is-a-message-of-hoppers-at-a-time-on-the.md)
- 129. [A worksite moves to another machine as one file](129-a-worksite-moves-as-one-file.md)
- 130. [Agents get the file of a conversation, and no search inside Hopper](130-agents-get-the-file-of-a-conversation-and-no-search.md)
- 131. [A worksite is made inactive, and never deleted](131-a-worksite-is-made-inactive-and-never-deleted.md)
- 132. [A worksite's folder changes everywhere in one step](132-a-worksites-folder-changes-everywhere-in-one-step.md)
- 134. [Claude Code is the default, and each worksite keeps the engines it was added with](134-claude-code-is-the-default-and-an-upgraded-hopper-keeps-omp.md)
- 135. [A channel says what belongs in it, and a Foreman asks which there are](135-a-channel-says-what-belongs-in-it.md)
- 136. [A walkthrough is kept whole in the store, pictures too, and never changes](136-a-walkthrough-is-kept-whole-in-the-store.md)
- 139. [A walkthrough shows work in progress, or a change that its maker names by commits](139-a-walkthrough-names-its-change-by-commits.md)
- 140. [A text that needs the person's review waits in the outbox, and is never sent twice by itself](140-a-text-waits-in-the-outbox-until-the-person-approves-it.md)
- 141. [A Foreman whose program crashed is started again, for as long as it takes, and told](141-a-foreman-whose-program-crashed-is-started-again-and-told.md)

### scripts

- 120. [Nothing builds while tests run side by side](120-nothing-builds-while-tests-run-side-by-side.md)

### web

- 10. [The TypeScript shapes are written by hand and checked by examples](010-the-typescript-shapes-are-written-by-hand-and-checked-by.md)
- 11. [The live feed always says where it stands first](011-the-live-feed-always-says-where-it-stands-first.md)
- 13. [The web app's addresses live after the `#`](013-the-web-apps-addresses-live-after-the-hash.md)
- 14. [Markdown is taken apart by `marked` and put together by us](014-markdown-is-taken-apart-by-marked-and-put-together-by-us.md)
- 15. [A draft keeps the key it was sent with](015-a-draft-keeps-the-key-it-was-sent-with.md)
- 19. [One tab holds the live feed for all, and a new connection reads everything again](019-one-tab-holds-the-live-feed-for-all-and-a-new-connection.md)
- 23. [An action whose answer got lost is not sent again by the app](023-an-action-whose-answer-got-lost-is-not-sent-again-by-the-app.md)
- 43. [Set-up commands for working copies are in `settings.json`](043-set-up-commands-for-working-copies-are-in-settings-json.md)
- 65. [A place is a category in the sidebar](065-a-place-is-a-category-in-the-sidebar.md)
- 66. [The terminal is the direct line to an agent](066-the-terminal-is-the-direct-line-to-an-agent.md)
- 78. [Settings can be changed in the browser, but for the way in](078-settings-can-be-changed-in-the-browser-but-for-the-way-in.md)
- 82. [The person sets a model and an effort for each role, and a Job has a level](082-the-person-sets-a-model-and-an-effort-for-each-role.md)
- 85. [The person talks in channels, and the rest of the app is for looking](085-the-person-talks-in-channels-and-the-rest-of-the-app.md)
- 97. [The agents of the open worksite can stand beside a channel or the Board](097-the-agents-of-the-open-worksite-can-stand-beside-a-channel.md)
- 99. [Each level of a Job has a model of its own, and a summary has the Foreman's](099-each-level-of-a-job-has-a-model-of-its-own-and-a-summary.md)
- 100. [The settings page has four tabs, and what belongs to one kind of agent stands together](100-the-settings-page-has-four-tabs-and-what-belongs-to-one-kind.md)
- 117. [Stop ends the agent's program, and only the person undoes it](117-stop-ends-the-agents-program-and-only-the-person-undoes-it.md)
- 127. [The summary on top of a channel is a paragraph or two about now](127-the-summary-on-top-of-a-channel-is-a-paragraph-about-now.md)
- 128. [A routine is a message of Hopper's at a time on the person's clock](128-a-routine-is-a-message-of-hoppers-at-a-time-on-the.md)
- 129. [A worksite moves to another machine as one file](129-a-worksite-moves-as-one-file.md)
- 131. [A worksite is made inactive, and never deleted](131-a-worksite-is-made-inactive-and-never-deleted.md)
- 132. [A worksite's folder changes everywhere in one step](132-a-worksites-folder-changes-everywhere-in-one-step.md)
- 134. [Claude Code is the default, and each worksite keeps the engines it was added with](134-claude-code-is-the-default-and-an-upgraded-hopper-keeps-omp.md)
- 135. [A channel says what belongs in it, and a Foreman asks which there are](135-a-channel-says-what-belongs-in-it.md)
- 136. [A walkthrough is kept whole in the store, pictures too, and never changes](136-a-walkthrough-is-kept-whole-in-the-store.md)
- 137. [What an agent made is shown closed off from Hopper, and walkthroughs have a section of their own](137-what-an-agent-made-is-shown-closed-off.md)
- 141. [A Foreman whose program crashed is started again, for as long as it takes, and told](141-a-foreman-whose-program-crashed-is-started-again-and-told.md)

### No one area

- 92. [What an Operator works through is a blueprint](092-what-an-operator-works-through-is-a-blueprint.md)

## Superseded

- 41. [The app learns who can be told of a post from the direct lines](041-the-app-learns-who-can-be-told-of-a-post-from-the-direct.md)
- 44. [The next words of whoever is asked answer a question](044-the-next-words-of-whoever-is-asked-answer-a-question.md)
- 48. [Questions are answered where they are listed, one card for each conversation](048-questions-are-answered-where-they-are-listed-one-card.md)
- 52. [A Float plan has a page of its own, and an agent's page leads to it](052-a-float-plan-has-a-page-of-its-own-and-an-agents-page-leads.md)
- 103. [A Foreman asks which channels there are](103-a-foreman-asks-which-channels-there-are.md)
- 116. [A channel has a summary for the person, written by a run of its own](116-a-channel-has-a-summary-for-the-person.md)
- 122. [A guarded agent writes nothing before the server has answered](122-a-guarded-agent-writes-nothing-before-the-server-has.md)
- 123. [The guard on omp judges the files that omp says a call changes](123-the-guard-on-omp-judges-the-files-that-omp-says-a-call.md)

<!-- index:end -->
