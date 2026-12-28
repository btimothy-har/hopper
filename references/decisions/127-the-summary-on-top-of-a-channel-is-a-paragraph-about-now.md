---
status: active
areas: [crates/domain, crates/protocol, crates/server, crates/store, web]
supersedes: [116]
---

## 127. The summary on top of a channel is a paragraph or two about now

The owner saw the summary of decision 116 on real channels for the first time in 0.4.0: "okay trying out this channel
sumamry doesnt work, i think it just needs to be simply paragraphed", and "the current summary pulls too much from the
past back as "to dos"". So it is one text of plain prose now: where the channel stands, what happened last, and the open
question if the newest posts ask one.

- **What was dropped:** four parts, `context`, `waiting`, `recap` and `decided`, as lists of points that each led to a
  post. The owner had asked for such parts, and they passed 53 tries on made-up channels.
- **Why it failed on real ones:**
  - `waiting` had no limit, and a point went only when a later post answered it. A question that nobody cared to answer
    stayed for good. The tries counted what was missing there, so they rewarded listing more.
  - It was written from the last summary and the posts after it, so whatever stood there once was carried on.
  - A run read the oldest posts first, and each run's result was shown. While a long channel took several, the banner
    said what had been open days ago. This was read in the code, and nobody compared it with the screen.
- **Written from the newest posts only, in one run,** however long the channel is: as many whole posts as fit into 30,000
  characters. The last summary is not read either, so nothing old can come back.
- **Given up knowingly:** a question that was asked long ago and never answered is not shown there any more, and no
  sentence leads to its post.
- **It opens with one sentence on the last thing that was finished,** if that is recent and gives the person something to
  use, such as a version that is out. Without it, nothing said that a version had gone live the day before. More than one
  was weighed and is not allowed, since a list of what was finished is the past again, which is what failed.
- **At most two paragraphs and 600 characters,** so that all of it fits on a phone. The instruction asks for less than
  500. A list, a heading or anything over the limit throws the answer away, and the last summary stays.
- **It is shown as plain text,** so asterisks and backticks of Markdown are taken out. Refusing them was weighed: it
  would throw away a good answer for a mark that nobody needs.
- **A day is named only where the person has to know it,** and never as today or tomorrow, since they read it on another
  day than it is written.
- **The summaries in the old form were thrown away** by the upgrade. Each open channel gets a new one in one run.

What stays from decision 116:

- **Why it is a run of its own:** the summary that Foremen read (decision 91) has other readers and stands for old posts
  only. Nobody but the person reads this one.
- **When:** once a channel has 15 posts, whoever wrote them, something is new since the last summary, and nobody has
  posted for three minutes. How far the person has read plays no part.
- **One thread watches all channels.** The store says which one is due, or when the next one will be, so there is no
  timer for each. Runs go one after another.
- **"As of" is when the posts were read,** not when the model was done. A post that comes in during the run is then
  counted as one since.
- **Who writes it:** the engine that works as the Foreman there, on the model for summaries (decision 99), with no tool
  and no folder, in five minutes at most. The log says for each run what it used.
- **When a run fails,** the last good summary stays with its time. The run is made once more after ten minutes, and
  then not until somebody posts. A restart of the server allows it again.
- **An archived channel keeps its last one** and gets no other until it is back.

Tried on 28 December 2026 with Claude Sonnet 5.6 at low effort on Claude Code, and with no other model: 28 runs on eight
made-up channels, while the words of the instruction were changed three times. All 28 answers were kept. They had 172 to
502 characters, and a run took 3 to 6 seconds. They were read and not scored.

- **Old questions:** four channels had some that nobody had answered, and none of the 16 summaries of them named one.
- **A channel like a real one,** with posts of the Foreman of 1,700 to 4,500 characters, something optional in nearly
  each, pasted release notes and two subjects by turns, was run four times before the first sentence was allowed and
  four times after. All eight were about the subject that the person had opened last, and no optional thing came back.
- **The first sentence:** three of those last four opened with the version that was out. The fourth opened with something
  that was ready and not out yet. The instruction now says that this does not count, and **that was not tried again.**
  Four runs on channels with nothing recent of the kind opened with where the talk stood, and invented nothing.
- **A long channel** of 275 posts with 69,000 characters was run three times. All were about its last four posts.
- **Not seen:** whether the model wrote any asterisks or backticks, since they are gone from what is kept.
