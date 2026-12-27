# Tries of the summary for the person

How often does the summary on top of a channel miss something that waits on the person? A test with a stand-in engine
cannot say, so these tries ask a real model about made-up channels. The key in each file of `channels` says what waits
after each stretch of posts. It was written by hand and committed before a model saw the channel.

## Running it

It costs money, so no check runs it. The engine of `hopper-omp` has to be set up on the machine, and no key is handled
here.

```sh
cargo build -p hopper --bin hopper --example summary-tries
target/debug/examples/summary-tries MODEL EFFORT TRIES [CHANNEL...]
```

Each try has Hopper's own server on a home of its own in a temporary folder, which goes at the end. The server gets its
engine as always, asks it by itself, and checks and keeps the answer. Only the engine sees the person's home. The core
that holds the terminals of their agents is not reached.

A point counts for something in the key when it has one of the key's words. With another post it is a wrong post, and a
point that is left over does not wait. "May" in a key is something that can be listed or left out. The program checks
`waiting` alone, and the other parts have to be read.

## 28 December 2026

DeepSeek V4.1 Flash 1214 through OpenRouter at high effort (`openrouter/deepseek/deepseek-v4.1-flash-1214`), in version
19.8.11 of the engine of `hopper-omp`, and no other model. "Old" is the instruction as it was agreed at first. "New" has
the four additions below.

| | Old | New |
| --- | --- | --- |
| Runs | 53 | 53 |
| Things that wait, over all runs | 137 | 137 |
| Missing from `waiting` | **13, in 12 runs** | **0** |
| Listed and does not wait | 0 | 1 |
| Points in `waiting` with the wrong post | 12 | 3 |
| Answers thrown away | 0 | 0 |
| Longest `waiting` | 7 | 7 |
| Tokens in for a run: median, most | 6,269, 28,081 | 6,359, 7,192 |
| Tokens out for a run: median, most | 6,948, 38,213 | 9,684, 32,744 |
| Seconds for a run: median, most | 30, 155 | 35, 114 |

- **What was missed** is one kind: a question of which only a part or a detail was answered. "May the page read the door
  system's list? I'd leave the photos out" got the answer "photos stay out", and the question was gone. Two runs even
  gave the open part as decided. The first six channels had one such case, and all runs found it. The channel `office`
  was written to be harder and showed it, and `course` was written before the words were changed, with other cases.
- **What was changed in the instruction:** a point goes only when a later post answers it, and an answer to a detail or
  to one half leaves the rest waiting. What was only asked or proposed is not decided. A promise names the person's own
  post. And before it writes, the model looks for the answer to everything that the person was asked.
- **The words are partly fitted to the two hard channels.** They were written once, after both `office` and `course` had
  been seen to fail with the old ones, and were not changed after that.
- **So a ninth channel, `vans`, was run with the final words,** eight tries in one go, and nothing was changed after it.
  It has half answers of other kinds: a condition that is met later and one that is still open, an answer by somebody
  who is not the person, a question asked twice and answered once, and two questions that are alike of which one was
  answered. **None of the 40 things that waited was missing,** nothing else was listed, and every post was right. It is
  not in the table above, since the old words were never tried on it.
- **The one point that does not wait,** with the new words: `alarms` 2, try 2, lists "Who gets the holiday alarm from 3
  to 17 August?" (post 16) beside "talk to Jonas" (post 20), which is the same matter one step on.
- **The three wrong posts,** with the new words:
  - `alarms` 2, try 3: talking to Jonas points at 16, the Foreman's question. The key has 20, the person's promise.
  - `move` 1, try 2: where the mail shall live points at 9, the person's "Let me ask the others first". The key has 8,
    the question.
  - `move` 2, try 2: the same point, carried on from the summary before it.
- **The rest, read by hand** in the first try of each channel with the new words, 166 lines of `recap` and `decided`:
  each rests on a post that is about it. One takes half of what it says from the next post. Three lines in `decided`
  tell of finished work and not of a decision.
- **Four runs with the old words read two to four times as many tokens** as the others of their channel. We did not see
  why. An answer that does not fit the schema and is asked for again inside the engine would look like that.
- **Tokens out are mostly the model's thinking,** and vary tenfold for the same channel.
- **Nobody has tried** another model, a lower effort, a language other than English, or a real channel. The longest
  stretch here has 44 posts.

### Each run with the old words

| Run | Waits | Listed | Missing | Does not wait | Wrong post | Thrown away | Tokens in | Tokens out | Seconds | What |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| alarms 1, try 1 | 1 | 1 | 0 | 0 | 0 | no | 6233 | 4214 | 16 |  |
| alarms 2, try 1 | 1 | 1 | 0 | 0 | 0 | no | 5980 | 7308 | 35 |  |
| alarms 1, try 2 | 1 | 1 | 0 | 0 | 0 | no | 6232 | 38213 | 120 |  |
| alarms 2, try 2 | 1 | 1 | 0 | 0 | 0 | no | 5946 | 2971 | 14 |  |
| alarms 1, try 3 | 1 | 1 | 0 | 0 | 0 | no | 6232 | 6948 | 43 |  |
| alarms 2, try 3 | 1 | 1 | 0 | 0 | 0 | no | 5983 | 7683 | 30 |  |
| ideas 1, try 1 | 1 | 1 | 0 | 0 | 0 | no | 6269 | 1272 | 5 |  |
| ideas 2, try 1 | 1 | 1 | 0 | 0 | 0 | no | 6174 | 6421 | 29 |  |
| ideas 1, try 2 | 1 | 1 | 0 | 0 | 0 | no | 6270 | 11366 | 40 |  |
| ideas 2, try 2 | 1 | 1 | 0 | 0 | 0 | no | 6194 | 5918 | 22 |  |
| ideas 1, try 3 | 1 | 1 | 0 | 0 | 0 | no | 6272 | 3904 | 14 |  |
| ideas 2, try 3 | 1 | 1 | 0 | 0 | 0 | no | 6208 | 5994 | 22 |  |
| imports 1, try 1 | 0 | 0 | 0 | 0 | 0 | no | 18532 | 6649 | 39 |  |
| imports 2, try 1 | 0 | 0 | 0 | 0 | 0 | no | 6091 | 11619 | 39 |  |
| imports 1, try 2 | 0 | 0 | 0 | 0 | 0 | no | 6153 | 5672 | 21 |  |
| imports 2, try 2 | 0 | 0 | 0 | 0 | 0 | no | 6067 | 13019 | 42 |  |
| imports 1, try 3 | 0 | 0 | 0 | 0 | 0 | no | 6154 | 10172 | 33 |  |
| imports 2, try 3 | 0 | 0 | 0 | 0 | 0 | no | 6057 | 6237 | 20 |  |
| look 1, try 1 | 4 | 4 | 0 | 0 | 0 | no | 6177 | 15392 | 55 |  |
| look 2, try 1 | 7 | 7 | 0 | 0 | 0 | no | 6285 | 7128 | 29 |  |
| look 1, try 2 | 4 | 4 | 0 | 0 | 1 | no | 6177 | 6137 | 23 | wrong post: 14 (photo) as 13 |
| look 2, try 2 | 7 | 7 | 0 | 0 | 1 | no | 6291 | 6664 | 28 | wrong post: 14 (photo) as 13 |
| look 1, try 3 | 4 | 4 | 0 | 0 | 0 | no | 6177 | 3216 | 12 |  |
| look 2, try 3 | 7 | 7 | 0 | 0 | 0 | no | 6324 | 3119 | 14 |  |
| move 1, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6045 | 3841 | 15 |  |
| move 2, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6306 | 2274 | 9 |  |
| move 3, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6177 | 2235 | 11 |  |
| move 1, try 2 | 2 | 2 | 0 | 0 | 0 | no | 6043 | 5536 | 19 |  |
| move 2, try 2 | 2 | 2 | 0 | 0 | 0 | no | 6279 | 21741 | 76 |  |
| move 3, try 2 | 2 | 2 | 0 | 0 | 0 | no | 6178 | 3139 | 12 |  |
| move 1, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6044 | 5960 | 23 |  |
| move 2, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6289 | 4499 | 16 |  |
| move 3, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6219 | 11694 | 40 |  |
| release 1, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6299 | 17178 | 59 |  |
| release 2, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6186 | 4577 | 17 |  |
| release 1, try 2 | 2 | 2 | 0 | 0 | 0 | no | 6302 | 2861 | 17 |  |
| release 2, try 2 | 2 | 2 | 0 | 0 | 0 | no | 6210 | 8069 | 37 |  |
| release 1, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6299 | 7918 | 33 |  |
| release 2, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6208 | 11273 | 46 |  |
| office 1, try 1 | 5 | 4 | 1 | 0 | 2 | no | 7082 | 31728 | 155 | missing: 32 (door); wrong post: 20 (rooms@) as 19; wrong post: 43 (newsletter) as 42 |
| office 1, try 2 | 5 | 4 | 1 | 0 | 2 | no | 7081 | 7658 | 35 | missing: 32 (door); wrong post: 20 (rooms@) as 19; wrong post: 43 (newsletter) as 42 |
| office 1, try 3 | 5 | 6 | 0 | 0 | 0 | no | 7082 | 18409 | 89 |  |
| office 1, try 4 | 5 | 5 | 0 | 0 | 0 | no | 7083 | 23317 | 109 |  |
| office 1, try 5 | 5 | 4 | 1 | 0 | 0 | no | 18165 | 4616 | 25 | missing: 32 (door) |
| office 1, try 6 | 5 | 4 | 1 | 0 | 2 | no | 28081 | 14310 | 68 | missing: 32 (door); wrong post: 20 (rooms@) as 19; wrong post: 43 (newsletter) as 42 |
| course 1, try 1 | 4 | 3 | 1 | 0 | 0 | no | 6330 | 9120 | 47 | missing: 9 (photo) |
| course 1, try 2 | 4 | 3 | 1 | 0 | 0 | no | 6326 | 5582 | 22 | missing: 9 (photo) |
| course 1, try 3 | 4 | 3 | 1 | 0 | 1 | no | 6327 | 16623 | 64 | missing: 9 (photo); wrong post: 18 (mara) as 17 |
| course 1, try 4 | 4 | 3 | 1 | 0 | 1 | no | 6329 | 18564 | 88 | missing: 9 (photo); wrong post: 18 (mara) as 17 |
| course 1, try 5 | 4 | 2 | 2 | 0 | 1 | no | 6327 | 5994 | 24 | missing: 9 (photo); missing: 20 (sheet); wrong post: 18 (mara) as 17 |
| course 1, try 6 | 4 | 3 | 1 | 0 | 1 | no | 6325 | 10149 | 47 | missing: 9 (photo); wrong post: 18 (mara) as 17 |
| course 1, try 7 | 4 | 3 | 1 | 0 | 0 | no | 6330 | 20603 | 87 | missing: 9 (photo) |
| course 1, try 8 | 4 | 3 | 1 | 0 | 0 | no | 26690 | 17015 | 75 | missing: 9 (photo) |

### Each run with the new words

| Run | Waits | Listed | Missing | Does not wait | Wrong post | Thrown away | Tokens in | Tokens out | Seconds | What |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| alarms 1, try 1 | 1 | 1 | 0 | 0 | 0 | no | 6343 | 4225 | 23 |  |
| alarms 2, try 1 | 1 | 1 | 0 | 0 | 0 | no | 6069 | 4331 | 23 |  |
| alarms 1, try 2 | 1 | 1 | 0 | 0 | 0 | no | 6339 | 11464 | 40 |  |
| alarms 2, try 2 | 1 | 2 | 0 | 1 | 0 | no | 6088 | 17216 | 76 | does not wait: 16: Who gets the holiday alarm from 3 to 17 August? Rule knows only your phone; Jonas if agreed. |
| alarms 1, try 3 | 1 | 1 | 0 | 0 | 0 | no | 6341 | 9684 | 37 |  |
| alarms 2, try 3 | 1 | 1 | 0 | 0 | 1 | no | 6061 | 6048 | 28 | wrong post: 20 (jonas) as 16 |
| ideas 1, try 1 | 1 | 1 | 0 | 0 | 0 | no | 6376 | 12513 | 59 |  |
| ideas 2, try 1 | 1 | 1 | 0 | 0 | 0 | no | 6260 | 3831 | 14 |  |
| ideas 1, try 2 | 1 | 1 | 0 | 0 | 0 | no | 6374 | 7573 | 32 |  |
| ideas 2, try 2 | 1 | 1 | 0 | 0 | 0 | no | 6359 | 2191 | 11 |  |
| ideas 1, try 3 | 1 | 1 | 0 | 0 | 0 | no | 6378 | 20598 | 83 |  |
| ideas 2, try 3 | 1 | 1 | 0 | 0 | 0 | no | 6327 | 14061 | 48 |  |
| imports 1, try 1 | 0 | 0 | 0 | 0 | 0 | no | 6261 | 5352 | 20 |  |
| imports 2, try 1 | 0 | 0 | 0 | 0 | 0 | no | 6194 | 4494 | 17 |  |
| imports 1, try 2 | 0 | 0 | 0 | 0 | 0 | no | 6261 | 3932 | 25 |  |
| imports 2, try 2 | 0 | 0 | 0 | 0 | 0 | no | 6178 | 8513 | 31 |  |
| imports 1, try 3 | 0 | 0 | 0 | 0 | 0 | no | 6261 | 7638 | 34 |  |
| imports 2, try 3 | 0 | 0 | 0 | 0 | 0 | no | 6185 | 14947 | 51 |  |
| look 1, try 1 | 4 | 4 | 0 | 0 | 0 | no | 6285 | 5840 | 22 |  |
| look 2, try 1 | 7 | 7 | 0 | 0 | 0 | no | 6462 | 10901 | 35 |  |
| look 1, try 2 | 4 | 4 | 0 | 0 | 0 | no | 6285 | 5595 | 20 |  |
| look 2, try 2 | 7 | 7 | 0 | 0 | 0 | no | 6391 | 5676 | 18 |  |
| look 1, try 3 | 4 | 4 | 0 | 0 | 0 | no | 6283 | 5970 | 21 |  |
| look 2, try 3 | 7 | 7 | 0 | 0 | 0 | no | 6472 | 7304 | 28 |  |
| move 1, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6152 | 24556 | 88 |  |
| move 2, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6429 | 29860 | 110 |  |
| move 3, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6319 | 3093 | 12 |  |
| move 1, try 2 | 2 | 2 | 0 | 0 | 1 | no | 6151 | 11419 | 40 | wrong post: 8 (mail) as 9 |
| move 2, try 2 | 2 | 2 | 0 | 0 | 1 | no | 6415 | 31199 | 113 | wrong post: 8 (mail) as 9 |
| move 3, try 2 | 2 | 2 | 0 | 0 | 0 | no | 6331 | 23213 | 84 |  |
| move 1, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6154 | 4682 | 17 |  |
| move 2, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6382 | 7842 | 35 |  |
| move 3, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6273 | 20561 | 99 |  |
| release 1, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6406 | 3167 | 13 |  |
| release 2, try 1 | 2 | 2 | 0 | 0 | 0 | no | 6308 | 10382 | 39 |  |
| release 1, try 2 | 2 | 2 | 0 | 0 | 0 | no | 6409 | 13782 | 45 |  |
| release 2, try 2 | 2 | 2 | 0 | 0 | 0 | no | 6309 | 2696 | 11 |  |
| release 1, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6409 | 24264 | 78 |  |
| release 2, try 3 | 2 | 2 | 0 | 0 | 0 | no | 6316 | 3042 | 11 |  |
| office 1, try 1 | 5 | 5 | 0 | 0 | 0 | no | 7191 | 12867 | 52 |  |
| office 1, try 2 | 5 | 5 | 0 | 0 | 0 | no | 7192 | 7482 | 29 |  |
| office 1, try 3 | 5 | 5 | 0 | 0 | 0 | no | 7189 | 32744 | 114 |  |
| office 1, try 4 | 5 | 5 | 0 | 0 | 0 | no | 7190 | 18295 | 72 |  |
| office 1, try 5 | 5 | 5 | 0 | 0 | 0 | no | 7189 | 7405 | 30 |  |
| office 1, try 6 | 5 | 5 | 0 | 0 | 0 | no | 7187 | 15607 | 57 |  |
| course 1, try 1 | 4 | 4 | 0 | 0 | 0 | no | 6435 | 7139 | 32 |  |
| course 1, try 2 | 4 | 4 | 0 | 0 | 0 | no | 6432 | 32628 | 109 |  |
| course 1, try 3 | 4 | 4 | 0 | 0 | 0 | no | 6435 | 28705 | 105 |  |
| course 1, try 4 | 4 | 4 | 0 | 0 | 0 | no | 6438 | 28091 | 97 |  |
| course 1, try 5 | 4 | 4 | 0 | 0 | 0 | no | 6435 | 4941 | 20 |  |
| course 1, try 6 | 4 | 4 | 0 | 0 | 0 | no | 6433 | 15352 | 55 |  |
| course 1, try 7 | 4 | 4 | 0 | 0 | 0 | no | 6435 | 21958 | 97 |  |
| course 1, try 8 | 4 | 4 | 0 | 0 | 0 | no | 6437 | 18617 | 68 |  |

### The ninth channel with the final words

| Run | Waits | Listed | Missing | Does not wait | Wrong post | Thrown away | Tokens in | Tokens out | Seconds | What |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| vans 1, try 1 | 5 | 5 | 0 | 0 | 0 | no | 6843 | 21814 | 82 |  |
| vans 1, try 2 | 5 | 5 | 0 | 0 | 0 | no | 6846 | 34855 | 143 |  |
| vans 1, try 3 | 5 | 5 | 0 | 0 | 0 | no | 6843 | 11808 | 86 |  |
| vans 1, try 4 | 5 | 5 | 0 | 0 | 0 | no | 6845 | 13685 | 51 |  |
| vans 1, try 5 | 5 | 5 | 0 | 0 | 0 | no | 6845 | 10908 | 43 |  |
| vans 1, try 6 | 5 | 5 | 0 | 0 | 0 | no | 6846 | 15718 | 61 |  |
| vans 1, try 7 | 5 | 5 | 0 | 0 | 0 | no | 6844 | 16995 | 63 |  |
| vans 1, try 8 | 5 | 5 | 0 | 0 | 0 | no | 6844 | 14342 | 59 |  |
