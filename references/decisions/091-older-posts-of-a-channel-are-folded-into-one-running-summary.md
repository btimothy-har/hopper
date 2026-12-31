---
status: active
areas: [crates/domain, crates/store, crates/server]
amended_by: [99]
---

## 91. Older posts of a channel are folded into one running summary

The owner asked for it: a channel is shortened like an agent's own conversation, and a ticket is not. A Foreman gets
one summary and the newest posts as they are, where it got the last 50 whole, however long they were.

- **When:** the 10 newest posts are never folded. Once those before them that are in no summary are together 10,000
  characters long, all of them go into the one summary, which is written anew each time. A post counts for its text
  and 200 characters around it. One run takes 60,000 characters at most, so a channel with a long past takes several.
- **Who writes it:** the server asks the engine that works as the Foreman there, in one run outside any session, as a
  check is. It gets no tool and no folder, so a post cannot make it do anything, and it costs only the reading and the
  writing. It may take five minutes.
- **The model is a role of its own,** `summary`, in the settings (decision 82). Where nothing is set it takes the
  Foreman's (decision 99).
- **What stays in it:** what was decided, what is open and what the person asked for, each with the number of its post.
  It is asked to stay under 4,000 characters, and is not taken when it has more than 8,000.
- **When it fails,** the summary before it stays, and the channel is tried again after ten minutes. The log says why.
  The server looks after each change and when it starts, so what a stop or a crash cut off is done then.
- **What a Foreman reads:** the summary, and then each post that is not in it yet. Right after a fold those are the 10
  newest. Until the next one there are a few more, or a read would leave out some without a word. When folding fails and
  they become too many, it gets the 10 newest and is told how many are missing and how to read them.
- **When the posts are long:** one read shows 30,000 characters of posts whole, the newest first. Of each other post it
  shows the first 500 characters and says so. 10 posts of the full length would otherwise be 80,000. The page before a
  post, which `before` asks for, has 10 posts and the same limit.
- **`post` opens one post whole by its number,** however old it is. Numbers count by worksite (decision 5), so a
  summary still leads to its posts after the worksite moved to another machine.
- **What a Foreman has not read still reaches it whole.** Only a post that was shown whole counts as read, not one that
  was cut, is missing or stands only in the summary. A read says how many of those wait, and `read_posts` without a
  channel brings them. What a subagent reads counts for nobody, or it would take the post from its Foreman.
- **After its conversation was shortened, and when it is new,** a Foreman is told the summaries of the open channels
  after everything else, 16,000 characters at most. It is told that a model wrote them, and to open the post behind a
  point before it acts on it.
- **Every post stays,** and the person sees the channel as before. An archived channel is left alone until it comes
  back.
