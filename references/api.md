# The API

What the server answers, for the web app and the command line. The shapes are in `crates/protocol`, and in TypeScript
in `web/src/wire.ts`. When this page and the program disagree, the page is wrong: fix it in the same pull request.

These routes are for the person. What a session calls, under `/agent/v1/`, is in [engines.md](engines.md).

## Rules for every route

- Bodies are JSON in UTF-8, and a request with a body says `Content-Type: application/json`. At most 256 KiB. Only a
  [file](#files) goes as it is.
- An unknown field in a request is refused, except beside an action on a ticket, where it is ignored.
- Times are milliseconds since the epoch. Ids are opaque.
- A worksite is a path, so it goes in the query, percent-encoded: `?worksite=%2Fwork%2Frepo`.
- A request that worked answers `200` with a body or `204` without one. A redirect is `303`.
- Everything under `/api/` is sent with `Cache-Control: no-store`.

A refused or failed request changed nothing and answers with an `ErrorResponse`. Show its `message` as it is.

| Status | `error` | Meaning |
| --- | --- | --- |
| 400, 405, 413, 415 | `invalid` | The request is malformed |
| 401 | `unauthorized` | Not signed in, or not any more. Show how to sign in |
| 403 | `forbidden` | This caller may not, or the host name or origin is not allowed |
| 404 | `not_found` | No such route or thing |
| 409 | `conflict` | It does not fit the current state. Read again, then decide |
| 500 | `internal` | Hopper failed. Its log says why |
| 503 | `unavailable` | Something it needs on its machine does not answer. The message says what to do |

**Sending again.** When the answer to a write is lost, the client cannot know whether it was written. Filing a ticket,
writing a post, keeping a comment and assigning a ticket with a text take a `key` that the client makes up, 1 to 64
letters, digits, hyphens or underscores. Send the same key again and the answer is what was written the first time.
Adding a worksite, marking as read, archiving and opening a channel are safe to repeat without one. For an action on a
ticket, read the ticket again first.

## Reaching the server

It listens on this machine alone, at port 7430. To reach it from a phone, put a proxy in front that speaks HTTPS, such
as Tailscale's `serve`, and allow the name it is reached under: on the settings page, with `hopper link ADDRESS`, or
in `hosts` in `settings.json`. A change counts at once. A request under any other name answers `403`, pages included.
A browser that asks for a page gets one that says how to allow the name.

The web app is served from everywhere outside `/api/`, under a content security policy that allows
scripts, styles and connections from this server alone. An inline `<script>`, an inline `<style>` or a `style`
attribute in HTML does nothing. Setting a style from a script works.

## Signing in

The person's own key is in a file that only they can read. The command line sends it as `Authorization: Bearer …` and
gets a link that works once and for ten minutes. The page that the link opens sends what stands behind its `#t=`, and the
browser gets the cookie `hopper_session`, which scripts cannot read. It is `Secure` when `Origin` or
`X-Forwarded-Proto` says HTTPS.

With that cookie, a write must come from the same origin, and the browser says so by itself: with
`Sec-Fetch-Site: same-origin`, whatever a proxy makes of the host, the port or the scheme. A browser leaves that header
out over plain HTTP to another machine, and then `Origin` has to equal `Host`. So there, a proxy that changes the host
or the port can show pages and pass on no write (decisions 24 and 98).

Where a link cannot reach the browser, the command line gets a code of six digits instead, and the sign-in page sends
it. A code works once and for five minutes. The fifth wrong try ends it, and so does a newer code.

| Route | Takes | Answers with |
| --- | --- | --- |
| `POST /api/v1/sign-in-links` | Nothing. Only with the person's key, never in a browser | `LinkResponse` |
| `POST /api/v1/sign-in-by-link` | `SignInByLink`, with what the link has as `t`. Needs no sign-in | `204`, and sets the cookie. `403` for a link that was used, is too old or was never made |
| `POST /api/v1/sign-in-codes` | Nothing. Only with the person's key, never in a browser | `CodeResponse` |
| `POST /api/v1/sign-in` | `SignIn`. Needs no sign-in, and must come from the same origin | `204`, and sets the cookie. `403` for every code that does not work, with one message for all |
| `GET /api/v1/me` | | `Me` |
| `POST /api/v1/sign-out` | Nothing | `204`. Ends this browser's sign-in and its live feeds |
| `GET /api/v1/health` | Needs no sign-in | `204` once the server can answer |

## Worksites

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/worksites` | | `WorksitesResponse`, by label: the active ones and the inactive ones |
| `POST /api/v1/worksites` | `AddWorksite` | `Worksite`. An added worksite answers as it is, and an inactive one is refused with `409`. Fails, and adds nothing, when its engines cannot be saved |
| `POST /api/v1/worksites/act` | `ActOnWorksite` | `204`. Make inactive answers once the worksite's agents have stopped, as Stop does (decision 131) |
| `PATCH /api/v1/worksites` | `RenameWorksite`: the name that is shown. A blank one is the folder's own | `Worksite` |
| `GET /api/v1/worksites/folder?worksite=` | | `FolderResponse`: whether the folder is there now |
| `POST /api/v1/worksites/folder/look` | `LookAtFolder` | `FolderLook`: what another folder would mean. Nothing is changed |
| `POST /api/v1/worksites/folder` | `ChangeFolder` | `Worksite` in its new folder, with all that is its own. A `label` is written with it: a blank one is the new folder's own, and without one the name stays |

A worksite starts with one channel, `general`, which cannot be archived.

### Another folder

For a repository that the person moved or renamed on the disk, or for another one that the worksite is to be in
(decision 132). Hopper moves no folder itself, and does not compare the repositories.

- `restarts` has the agents that run. Name them before the person says yes: each is restarted once, in its conversation.
- `new_checkout` says that the Foreman gets a new checkout, since its own belongs to another repository than the one in
  the new folder.
- Refused with `400` for a folder that is not there. Refused with `409` for the folder of another worksite, while an open
  Job has a working copy that is not where it was or does not belong to the repository there, which the message names,
  and while an agent is being started or stopped. The message says what to do, and nothing has changed.
- `former` in a `Worksite` has the folders that it was in. An address or a link with one of them means the worksite.

### Moving one to another machine

One file holds all of a worksite but its repository, its transcripts and whatever lets somebody in (decision 129).

| Route | Takes | Answers with |
| --- | --- | --- |
| `POST /api/v1/exports` | `ExportWorksite` | `Export`, once the file is ready |
| `GET /api/v1/exports/{id}` | | The file, to be saved |
| `POST /api/v1/imports` | The bytes of such a file as the body, with any `Content-Type` or none | `Import`: what is in it. Nothing is taken in yet |
| `POST /api/v1/imports/{id}` | `TakeIn` | `Worksite`, with all of it, or a refusal, and then nothing has changed |

- An export is read the way an import would read it before it is answered. `400` says what no import would take, such as
  "the title of ticket 12", and then there is no file.
- `open_jobs` names the Jobs that were open when the file was made. They are closed on the other side.
- Show `setup` before the person says yes: it is a command that this machine would run. Without `with_setup` it is left
  out.
- An import is refused with `400` for a file that is not whole or not one of ours and for a folder that is no
  repository, with `409` for a file of a newer Hopper, a folder that is a worksite with something in it, and a worksite
  that is here already, and with `413` for a file above 2 GiB. The message says what to do. After a refusal of `TakeIn`
  the file still waits, so another folder can be given.
- One export and one import wait at a time, for an hour. A newer one takes its place, and then the older one answers
  `404`.

## Routines

What the person wants a worksite's Foreman to look at, on certain days at a certain time (decision 128). A Foreman sets
them up with a tool, on the person's word.

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/routines?worksite=` | | `RoutinesResponse`, by name |
| `PATCH /api/v1/routines/{id}` | `EditRoutine` | `Routine`. Switched on again, it counts from now |
| `DELETE /api/v1/routines/{id}` | | `204`. `404` for one that is gone already |

- `time` is what the clocks of `zone` show. `next_at` is `null` while a routine is switched off.
- `last_run_at` is when it was handed to a Foreman. What came of that is not known.
- While `channel_archived` is true, it is paused: `next_at` goes on, and nobody is told.
- The live feed says `routines_changed` for every change in a worksite, a run too.

## Settings

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/settings` | | `SettingsResponse`: what `settings.json` says now, with the usual value for the rest |
| `PATCH /api/v1/settings` | `EditSettings` | `SettingsResponse` |
| `GET /api/v1/engines` | | `EnginesResponse`: which engines there are and whether each can work. It asks their programs, so it may take a while |

- `version` in a change is the one from the answer that the person looked at. When the file is another one by now, the
  change is refused with `409`: read it again and show what is new.
- A map in a change replaces the whole one. What a change leaves out stays.
- `port` is changed only in the file. A change that names it is refused.
- `hosts` has the names besides this machine's own that the server answers to, each without scheme, port and path.
- `setup` has a shell command by worksite. As any map it replaces the whole one, so a worksite that is left out has no
  command. A command that is new or changed is refused when it is blank or holds a NUL character; one that the file has
  already is taken as it is.
- `models` has what each engine works with, by its name: a `model` and an `effort` for `foreman`, `job_high`,
  `job_default`, `job_low`, `checker`, `summary` and `subagents`. `worksite_models` has the same for a worksite, and
  what is `null` there comes from `models`. What is `null` in both of them `job_high` and `job_low` take from
  `job_default`, and `summary` from `foreman`. Any other `null` leaves it to the engine (decisions 99 and 105).
- `offers` of an engine has the models that this person can use, each with the efforts it takes, or `models_problem`
  when the engine did not list them. It also has all its words for efforts, and whether subagents can have a model or an
  effort of their own.
- `known_engines` has the names of the engines here, the default first. So everything that is set can be shown before
  `/api/v1/engines` has answered, or when it cannot.
- `worksite_engines` has the engines of each worksite, which `POST /api/v1/worksites` copies from `engines` when it adds
  one. A later change of `engines` leaves them (decision 134).
- `problem` says why the file cannot be read. What is shown is then what held before, and a change is refused.
- A change counts at once, except for what `waits_for_restart` names. No event on the live feed tells of one.

## Tickets

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/tickets` | `worksite`, `state`, `label`, `limit` | `TicketsResponse` |
| `POST /api/v1/tickets` | `FileTicket` | `Ticket` |
| `GET /api/v1/tickets/{number}?worksite=` | | `TicketDetail` |
| `PATCH /api/v1/tickets/{number}?worksite=` | `EditTicket` | `TicketDetail` |
| `POST /api/v1/tickets/{number}/act?worksite=` | `ActOnTicket` | `Ticket` |
| `POST /api/v1/tickets/{number}/assign?worksite=` | `AssignTicket` | `AssignResponse` |
| `POST /api/v1/tickets/{number}/withdraw?worksite=` | Nothing | `Ticket`. Takes the assignment back |
| `GET /api/v1/labels?worksite=` | | `LabelsResponse`, by name |

For the list, everything is optional. Without `worksite` it covers every worksite. `state` is one state or several
joined by commas, and without it closed tickets are left out. `label` is one label. `limit` is 1 to 1000, and 500
without it. The order is by state, as in `TicketState`: ready tickets by rank, closed ones by the newest change, and the
rest by number.

A new ticket starts as `new`. Everything that moves it is an action:

| Action | From | To | Needs `text` |
| --- | --- | --- | --- |
| `promote`, at `rank` or the top | new | ready | |
| `rerank`, to `rank` | ready | ready | |
| `claim` | ready, or blocked by you | claimed | |
| `block` | claimed by you | blocked | Yes |
| `finish` | held by you | done | Yes |
| `release`, to `rank` or where it stood | held by you | ready | Yes |
| `return`, to `rank` or where it stood | done | ready | |
| `close`, with a `reason` | anything but closed | closed | |

Hopper writes a Job's first message about a ticket from what `AssignTicket` holds, and posts it in the ticket. A Job that
had the ticket before gets `text` alone (decision 93).

`text`, `branch` and `pull` go with any action. Each action becomes an entry in the ticket's conversation. To talk
about a ticket without moving it, post in its conversation.

## Conversations

A channel, a ticket's own, or the direct line between the person and one agent. A ticket's `conversation_id` names its
conversation.

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/conversations` | `worksite`, `archived` | `ConversationsResponse` |
| `POST /api/v1/channels` | `OpenChannel` | `Conversation`. An open channel answers as it is. Only the person opens, edits and archives them |
| `PATCH /api/v1/channels/{id}` | `EditChannel` | `Conversation`. Changes what is there, all or nothing. `general` keeps its name |
| `GET /api/v1/channels/{id}/summary` | | `ChannelSummaryResponse`. Its `summary` is `null` while the channel has none. `404` for a conversation that is no channel |
| `GET /api/v1/conversations/{id}/posts` | `before`, `limit` | `PostsResponse` |
| `POST /api/v1/conversations/{id}/posts` | `WritePost` | `Post` |
| `POST /api/v1/conversations/{id}/read` | `MarkRead` | `204` |

- The list has channels by name, then direct lines and then tickets, each with the newest post first. Without
  `worksite` it covers every worksite. Archived channels are left out unless `archived=true`. A closed ticket, or the
  line to an agent whose work was closed, is there only while it has something unread.
- Posts come as the newest page, oldest first within it. `limit` is 1 to 200, and 50 without it. For the page before,
  send `before` with the first id you have.
- A post's `id` is for these routes. Its `number` counts by worksite and is what agents know it by, also in `by` of a
  receipt that is `answered` (decision 5).
- Reading a page marks nothing as read. The client says so with the newest id that was on the screen. Marking never
  goes backwards.
- An archived channel can be read but takes no posts.
- A channel's summary is for the person who comes back to it. Its `text` is one or two paragraphs of plain prose with an
  empty line between them, at most 600 characters in all.
- It is written from the newest posts only. `through` is the newest of them, and `as_of` is when they were read.
  `posts_since` counts those after it. Read the route again when the feed says `summary_changed` or `posted` for the
  channel.
- A summary is written once a channel has 15 posts, something is new and nobody has posted for three minutes. When that
  fails, the last one stays. An archived channel keeps its last one.
- A post is for the agent that holds the ticket or finished it, the agent whose direct line it is, every agent in
  `mentions`, and in a ticket the Foreman of its worksite. In a channel that Foreman gets every post of the person.
  What the person wrote in either while no Foreman was there has no receipt, and the next Foreman gets it, but not
  what it did to a ticket. Each has a receipt on the post:
  `posted`, then `taken` once it entered a turn of the agent or the agent read it with its tool, then `answered`.
  Everybody else only sees it as unread. Naming an agent that cannot read the conversation is refused.
- What an agent writes in a conversation answers every post that it had read there. The end of a turn answers nothing:
  what an agent says in its own chat is posted nowhere. When it finished a turn without a word in an open ticket where
  the person or another agent had written to it, Hopper tells it so in its direct line, once for each time. For what
  other Operators wrote it says so three times at most in one ticket, until the person or a Foreman writes there again.
  A post in a direct line stays `taken`, since the answer is at the agent's terminal.
- `unanswered` counts the person's posts in a channel or a ticket of which no receipt is `answered`, also those that no
  Foreman has had yet. In a direct line it is 0.
- A question is a post like any other: a Foreman asks the person in a channel, and an Operator asks its Foreman in the
  ticket.

## Files

| Route | Takes | Answers with |
| --- | --- | --- |
| `POST /api/v1/attachments?name=` | The bytes of one file as the body, with any `Content-Type` or none | `Attachment` |
| `GET /api/v1/attachments/{id}` | | The bytes |

- Send each file first, and then the post with their ids in `attachments`. The text may then be empty. Only the person
  sends files, in any conversation.
- A file has 1 byte to 10 MiB (10,485,760 bytes), and a post at most 10 files. A larger file answers `413`.
- `name` is the file's own name, percent-encoded, with at most 200 characters. Of a path only the last part is kept,
  and characters that would break or turn the line are replaced, so show the name from the answer.
- `type` comes from the content and not from the name or the sender. The four image types can be shown in an `<img>`
  with the route as its `src`. A browser saves everything else and never opens it as a page.
- A file belongs to one post. A post that names a file of another post, or one that is gone, is refused with `409`, and
  the person has to choose it again. One that no post named goes after a day.
- A file goes 30 days after its last use, or after `leftover_days` in `settings.json`. Opening it is a use, and so is
  telling an agent of it. It stays while a ticket that is not closed has it or names it (decision 88). When it goes, the
  post keeps it with `removed_at` set, a `receipt` change says so, and the route answers `404`. Show the name without a
  link.
- When the answer to a file is lost, send it again. The first one goes by itself.

## Walkthroughs

An agent leads the person through its work, one stop at a time, and they comment on any part of it (decision 136). A
walkthrough belongs to a ticket and has a number in its worksite, written `W12`. It never changes and is never deleted.
When the work changed, its agent makes another one, and `newer` names the newest of the same ticket.

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/walkthroughs` | `worksite`, `search`, `ticket`, `limit` | `WalkthroughsResponse`, the newest first |
| `GET /api/v1/walkthroughs/{number}?worksite=` | | `WalkthroughDetail`: all but its files and the lines of its diff |
| `GET /api/v1/walkthroughs/{number}/file?worksite=&name=` | | The bytes of a file |
| `GET /api/v1/walkthroughs/{number}/diff?worksite=` | `path` | `DiffResponse`: every file with its lines, or the one at `path` |
| `POST /api/v1/walkthroughs/{number}/comments?worksite=` | `KeepComment` | `Comment`, which is not sent |
| `PATCH /api/v1/walkthroughs/{number}/comments/{comment}?worksite=` | `EditComment` | `Comment` |
| `DELETE /api/v1/walkthroughs/{number}/comments/{comment}?worksite=` | | `204`. `404` for one that is gone already |
| `POST /api/v1/walkthroughs/{number}/send?worksite=` | Nothing | `CommentsResponse`: every comment there is, all of them sent |
| `POST /api/v1/walkthroughs/{number}/read?worksite=` | `ReadComments` | `204` |

- `search` finds words in the title, the stops, the names of things and the ticket, spelled roughly, and a number such
  as `W12`. `limit` is 1 to 500, and 100 without it.
- Without `worksite` the list has those of every worksite that is not inactive. `ticket` needs its `worksite`. `unread`
  counts the comments that the person has not read in all that fit, also in those that the limit left out.
- The content of a thing is its `text`, or the file that its `file` names. Of `code`, `file` is a path in the
  repository, and its lines are in the diff. `points` has the places that count in that version.
- A file is sent so that nothing in it can run, and a browser that opens its address saves it. A picture, an SVG too,
  can be the `src` of an `<img>`. Everything else is read as text.
- The diff is the one of when the walkthrough was made. A file is there as a whole, in one part with the changes in it.
  `cut` says where that was too much: above 512 KiB a file has only what changed and a few lines around it, and so have
  the files that no stop shows once all of them have 4 MiB. What is still too large has no lines.
- `shows` says which change that is (decision 139). `work` is the work of its maker as its files were then, compared
  with the commit `from`. `commits` is a change that its maker named, by the full ids of its two ends, and `pulls` has
  the addresses of its pull requests, if any. `from` is `null` when it began with the first commit there is. All code is
  that of `to`. `shows` is `null` for a plan, and for a walkthrough from before this was kept. When every file in
  `changes` is `unchanged`, there is no diff.
- A file without a `stop` in `changes` is one that no stop names. Show those, so that nothing is hidden.
- A comment is the person's alone until it is sent: every browser of theirs shows it, and no agent sees it. Until then
  it can be changed and taken back. At most 50 wait.
- `place` says what a comment is about, and the answer has the place in words as `label`. An answer has the `place` of
  the comment that it is under. An answer to an answer stands under the same comment. One that is not sent takes no
  answer.
- Sending puts one post into the ticket's conversation, with `comments` naming what it brought. Its text says only their
  numbers. It reaches the agent that made the walkthrough, and the Foreman as every post in a ticket does. Once that Job
  is closed, the Foreman alone. An agent is handed the comments themselves with it, each with its place in words. When
  nothing waits to be sent, nothing is posted, so it is safe to repeat.
- An agent's comment is sent as it is written. `unread` counts those after `read_through`, which `read` moves and which
  never goes backwards.
- The feed says `walkthrough_changed` for a new walkthrough and for everything about its comments.

## Outbox

A text that needs the person's review waits in the outbox until they approve it (decision 140). It belongs to a ticket
and has a number in its worksite, written `O12`. All these routes are the person's alone: an agent's key gets `403`.

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/outbox` | `worksite`, `ticket`, `limit` | `OutboxResponse` |
| `GET /api/v1/outbox/{number}?worksite=` | | `OutboxDetail`: the text with all its versions and comments |
| `POST /api/v1/outbox/{number}/act?worksite=` | `ActOnText` | `OutboxDetail`, as it is afterwards |
| `POST /api/v1/outbox/{number}/comments?worksite=` | `KeepTextComment` | `TextComment`, which is not sent |
| `PATCH /api/v1/outbox/{number}/comments/{comment}?worksite=` | `EditComment` | `TextComment` |
| `DELETE /api/v1/outbox/{number}/comments/{comment}?worksite=` | | `204`. `404` for one that is gone already |

- Without `worksite` the list has the texts of every worksite that is not inactive. `ticket` needs its `worksite`.
  `limit` is 1 to 500, and 100 without it. Those that are not over come first. `waiting` counts those that need the
  person (waiting, not sent, and not known), also those that the limit left out.
- `approve` names the `version` and the number of `approvals` that were on the screen, and is refused with `409` when
  either is old. The command runs 5 seconds later, until when `stop` takes the yes back. `approve` also sends again
  what was not sent, or what nobody knows of, and `settle` says for the latter whether it was sent.
- A comment is about lines of the Markdown of one `version`, or about a remark of it by its number, and the answer has
  that place in words as `label`. It is the person's alone until it is sent, and until then it can be changed and taken
  back. One that was sent stays, and `409` says so.
- A comment has 1 to 2000 characters and at most 50 wait. A new one is taken while the text waits, is with its agent,
  or was not sent. Writing one again with the same `key` answers with the first.
- `send_back` sends all that wait, in one post in the ticket's conversation, and `refuse` takes them along. The post's
  `text_comments` names the text and their numbers, and its words say only those. Their words are with the text. An
  `approve` is refused while one waits.
- The feed says `outbox_changed` for a new text, for every version, for every change in how one stands, the start
  and the end of its sending too, and for everything about its comments.

## Waiting on you

`GET /api/v1/waiting` answers with `WaitingResponse`: the Blueprints that are held, and the agents that do not go on
without the person, in every worksite. Those are the agents that are `blocked`, `failed` or `ended`, and those that are
`idle` or `done` while they hold tickets. One that is `stopped` is not among them. One whose blueprint is held shows
only as that blueprint, and one whose blueprint is being checked waits for nobody. Held Blueprints and Operators that
ended are the Foreman's to deal with, and it is told of them again until it does (decision 84), but for those of an
Operator that the person stopped (decision 117). Read it again on every change that says `posted`, `agent_changed` or
`blueprint_changed`, or that a ticket moved.

## Agents

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/agents` | `worksite`, `closed` | `AgentsResponse`: by worksite, Foreman first, then Operators by name |
| `GET /api/v1/agents/{id}` | | `Agent` |
| `POST /api/v1/foremen` | `StartForeman` | `Agent`, the Foreman. One that is there already answers as it is |
| `POST /api/v1/jobs` | `OpenJob` | `Agent`, the Operator |
| `POST /api/v1/agents/{id}/stop` | Nothing | `Agent`, stopped. Ends its program |
| `POST /api/v1/agents/{id}/restart` | Nothing | `Agent`. Ends its session if it has one, and goes on with the same conversation in a new one |
| `POST /api/v1/agents/{id}/close` | Nothing | `Agent`, closed |
| `GET /api/v1/agents/{id}/terminal` | | `AgentTerminal`: what `hopper open` needs to attach on the same machine |
| `GET /api/v1/agents/{id}/screen` | | `Screen`: what its terminal shows, also after it ended by itself |
| `POST /api/v1/agents/{id}/keys` | `PressKey` | `204` |
| `GET /api/v1/agents/{id}/transcript` | `from` | `TranscriptResponse` |
| `GET /api/v1/agents/{id}/scratchpad` | | `EntriesResponse`: every note of a Foreman's worksite, struck ones too, oldest first |

- A worksite has one Foreman at a time. A Job needs one, and a Foreman closes only once its Jobs have. `floor_id` names
  one run of a Foreman, from its start until it is closed.
- `level` of a Job is `high`, `default` or `low`, and picks its model in the settings. It is given when the Job is
  opened, is `default` without one, and does not change. A Foreman has none.
- Opening answers at once with an agent that is `starting`. Making a working copy can take minutes. If something goes
  wrong, the agent is `ended` and says why, and it can be restarted or closed. While the worksite's set-up command runs
  for it, `starting` has a `line` that says so, and `null` otherwise. That is kept in memory only: after a server
  restart in the middle of the command the agent is `ended`.
- `ended` has `again` while Hopper is to start a Foreman again by itself, since its program ended although nobody asked
  for that (decision 141): `tries` is how many there were since it last stayed up, and `at` when the next one is due.
  `stop` keeps it down. `again` is `null` for everybody else.
- `stop` ends the agent's program, and with it the turn and what it left running. The agent is `stopped` then and keeps
  its conversation, its tickets and its working copy. Neither a post nor a start of the server starts it: `restart`
  does. One that does not run and has no `again` is refused with `409`. A program that the agent set loose from itself,
  such as with `nohup`, can go on.
- `stop`, `restart` and `close` can answer with a `503` that begins with "Its Stop is not finished", or Restart or
  Close. The program is gone then and something that it had started may still run, or the terminals stopped answering on
  the way and nobody can tell whether it runs. That is no refusal: the agent is `failed` with the same line, and what
  was asked for is tried again every few seconds until it is done, also by the next server. Another of the three can be
  asked for between two tries and takes its place. During a try all three are refused with `409`, and what was asked for
  before goes on. During one of Hopper's own tries the refusal says that, names which of the three is not finished, and
  says to wait or to end the program that survives. During a try that somebody asked for it says "try again shortly".
- Of an agent that is being closed and has nothing running any more, `stop` and `restart` are refused with `409`, since
  its folder may be gone. While a Foreman is being closed, a Job in its worksite is refused with `409`.
- `outdated` is `true` for an agent that runs and that `restart` would start with other engine files, tools or flags
  than it has, as after an upgrade that changed them. It is `false` for every other agent. A changed model or effort
  setting does not set it. Nothing restarts it by itself. See [engines.md](engines.md#what-a-running-agent-keeps).
- `checking` is the step of an Operator's blueprint that is being checked, counted from 1, and `null` otherwise. The
  Operator is `working` while it waits for the result in a call. When that call was cut off, for example by `restart`,
  the check goes on without it.
- Closing a Job ends the session, releases its tickets to the queue and removes the working copy. What was not
  committed is saved as a patch first, and the copy stays when it cannot be saved. The agent's `note` says which. Its
  branch goes too when its work has landed on the default branch, and stays otherwise. This can take a while.
- Without an answer from the terminals, `stop`, `keys`, `screen`, `restart` and `close` are refused with `503` and
  change nothing. Where one of the three is already not finished, another takes its place all the same. While an agent
  is just being started, stopped or closed, `stop`, `restart` and `close` are refused with `409`. While Hopper looks
  whether the agent's session is gone, they wait for that for up to 10 seconds. After that they are refused with `503`
  and change nothing.
- An agent whose terminal was lost, for example with a restart of the machine, starts again by itself. One whose program
  ended does not. One whose engine has not called yet is `starting` for as long as its program runs, and `since` says
  from when.
- Closed agents are left out of the list unless `closed=true`.
- When the state of an agent cannot be known, it is `unknown` and never the last one that was seen.
- The transcript holds whatever the agent saw, secrets included. Without `from` it starts at the beginning. Ask again
  with `next` until `entries` is empty, and then every second or two while it is on the screen. When `fresh` is true,
  throw away what you had. It is empty until the engine wrote something, and that can be after the first turn. The
  screen has no change of its own either.

## Blueprints

An Operator's blueprint for its Job: steps that are worked on one after another. The server has each step checked before
the next one opens.

| Route | Takes | Answers with |
| --- | --- | --- |
| `GET /api/v1/blueprints` | `worksite`, `agent`, `over` | `BlueprintsResponse`. Blueprints that are over only with `over=true` |
| `GET /api/v1/blueprints/{id}` | | `Blueprint` |
| `POST /api/v1/blueprints/{id}/act` | `ActOnBlueprint` | `Blueprint` |

- The open step is the first one whose `ended` is `null`. Its `items` are what the Checker found, and all of it must be
  fixed. Only an older blueprint has some with an `S`: those were suggestions, and nobody has to answer them.
- An item has a `criterion` when a criterion or a goal does not hold. Its `text` is then how the Checker knows. Anything
  else that the change breaks has `evidence`: how to see it, and whether the Checker ran something that showed it
  (`reproduced`) or only read the code (`read`).
- A blueprint that is `held` goes on only when the person or the Foreman answers. `because.kind` says what fits:

| `because.kind` | Why | Answers |
| --- | --- | --- |
| `declined` | The Operator will not fix something that the Checker says must be | `approve` lets it be, `refuse` has it fixed |
| `not_settled` | The third look, or a later one, still found something | `approve` lets the step pass, `continue` gives a direction |
| `check_failed` | The Checker failed or took too long | `continue` checks again, `approve` lets the step pass unchecked. A Foreman has to say why |
| `not_checked` | The Checker found nothing wrong, and could not check what is in `what` | `approve` lets the step pass, `continue` gives a direction. A Foreman has to say why it may pass |
| `change_asked` | The Operator wants other goals, or other criteria for the open step | `approve`, `refuse` |

- `text` goes to the Operator. It is needed for `refuse` and `stop`, and for `continue` unless it checks again.
- `hold` is the number from the blueprint that is on the screen. When the blueprint is held for something else by now,
  the answer is refused with `409`, so nobody approves what they have not seen.
- `stop` ends a blueprint that is not over. What was done stays in the working copy.
- `checks` on a step has one entry for each run of a check, with the tokens that each model `used`. `used` is empty
  when the engine did not say, and while it runs.
- A run has `started_at`, `ended_at` and `limit_ms`. While a blueprint is `checking`, the last entry of the open step
  with that number and no `ended_at` is running. An earlier one without an end was cut off when the server ended, and
  the server ran the check again. All three are `null` for a check from before they were kept.
- `GET /api/v1/blueprints/{id}/steps/{step}/checks/{run}/record` says what the Checker did in a run. The step, and the
  run among the `checks` of that step, are counted from 1. It takes `from` and answers with a `TranscriptResponse`, as
  the transcript of an agent does. Keys are hidden by their form or the name beside them, so one of an unknown form can
  be in it. It is `404` while the check runs, when the server ended during it, and `leftover_days` after it.
- `GET /api/v1/blueprints/{id}/steps/{step}/checks/{run}/account` says what the time of that run went on, as a
  `CheckAccount`. It is worked out from the record, so it is `404` whenever the record is. Time in which two calls of
  one row or one tool ran counts once. A call in `unanswered` has no length: the record has no answer to it, which does
  not say that it was the one that was cut off. A Checker may work on for a while after its check was stopped: the
  record has that too, and the account ends with the check.
- A check may take an hour, or `check_minutes` in `settings.json`. A server that starts again runs open checks again.
- While a blueprint is not over, its Operator cannot finish its tickets. Closing the Job stops the blueprint.
- A step that was `approved` did not pass its check. Show the two differently.

## The live feed

`GET /api/v1/changes` answers with server-sent events and stays open. An event says what to read again and never
carries what anybody wrote.

| Event | Data | What to do |
| --- | --- | --- |
| `ready` | `FeedPosition` | Always first, unless `resync` is. Changes follow from here |
| `change` | `Change` | Read again what it names, if it is on the screen. Ignore a `type` you do not know. When a ticket moves, the ranks of others in its worksite may have moved too |
| `resync` | `FeedPosition` | You missed something that cannot be told any more. Read everything again |

Each event's id is a cursor. A browser that reconnects sends the last one by itself as `Last-Event-ID`. A page that
starts a new connection sends it as `?after=`, and the header wins when both are there. Without either, the feed
starts from now.

To miss nothing: open the feed, wait for `ready`, then read the data. A change that arrives meanwhile may name
something you have just read, which does no harm. The server sends a comment every 15 seconds, so that a dead
connection shows. The feed ends when the sign-in does. Connecting again then answers `401`.
