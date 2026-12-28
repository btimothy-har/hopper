---
status: active
areas: [crates/domain, crates/server, agents]
---

## 108. What a Checker did is kept for 30 days, with keys hidden

macOS asked the owner to let "hopper" into something, and nobody could say which agent had set that off: a check left
nothing behind. The owner: "i think we should still keep checker transcripts though".

- **The engine hands it over with its answer,** in the form of a transcript, and keeps nothing itself. Nothing of it
  lands among the person's own conversations. A check that is stopped at its limit has it too, with the call that ran
  then. That is the check people ask about.
- **One file for each run of a check,** in `checks` beside the store, for the person's account only. It is named after
  the blueprint, the check and its start, so the store has nothing more to keep.
- **It goes 30 days after the check,** by the same `leftover_days` as what agents leave behind (decision 73), and not
  with the Job. Jobs close within hours, and the question may come later. The age of the file decides, so one that a
  crash left goes too.
- **Keys are hidden before the file is written:** the values of environment variables whose names say that they are
  keys, what stands beside such a name, and keys of a well-known form. A name is a guess, and it hides too much rather
  than too little:
  - Secret, password, passwd, passphrase, pwd, token, credential, cred, auth and private hide wherever they stand in a
    name, and nothing overrules them.
  - Key, keys, pass and pw hide as a word of a name or at the end of one, unless the name ends with what its value is
    about, such as `SSH_KEY_PATH`.
  - A value of digits only is left alone, such as a count of tokens, unless the name says password or secret, where
    nothing is counted.
  - `PWD` and `OLDPWD` are no keys. They hold the folder a shell is in, and hiding that wherever it turns up would take
    the paths out of a record.
- **Beside such a name, a value is hidden in these forms and in no other:** `NAME=value`, `name: value` and
  `name = value` on one line, with or without quotes around the name and the value, the same in JSON inside a text, and
  `--name value`. Elsewhere it is a guess at every notation there is, and hiding whatever follows a telling name would
  take plain words out of a record that is there to be read.
- **So these get through,** unless the value is in the environment or of a well-known form:
  - a value written in another way beside its name: `'password' => 'x'`, `password := "x"`, `define('DB_PASSWORD', 'x')`,
    the line of a `.netrc`, a list in brackets or on the next lines, and a name that a terminal coloured;
  - a value with no telling name beside it;
  - a short word such as `password: hunter`, since code has a type or another name there.

  A value from the environment gets through when it is under 8 characters and printed without its name. The page warns
  that a key can get through. What limits the harm is the rest: the file is for the person's account only, and goes
  after 30 days.
- **omp itself writes its conversation into a private temporary folder** while it runs, keys included. The folder goes
  when the check is over.
- **The person reads it on the Job's page,** and a Foreman gets the file's path in `read_blueprint`. An Operator does
  not: it is told what was found, and not how it was looked for.
- **What its time went on is worked out from the record** whenever somebody asks: the longest calls, the time of each
  tool, and the calls without an answer. Nothing more is stored, so it hides what the record hides and goes with it.
  - The person has all of it. A Foreman has the longest calls of each look in `read_blueprint`, and two sentences in the
    notice that a check gave no result. That notice is a post, so it stays. An Operator has none of it, for the same
    reason as above, so the reason of a hold, which it can read, does not say it either.
  - A call without an answer is called that and gets no length. Engines were seen writing an answer for the call that
    they cut off while they shut down, so a missing answer does not say which one was cut off.
  - It ends with the check. When a check is stopped, its Checker works on for a while, and the record has that too.
  - Calls can run at the same time. The time of one command or one tool counts once, and where others ran beside it, the
    account says so.
  - In the notice another agent's command stands in Hopper's own words. So it is one printable line of at most 80
    characters, in backticks that it cannot end.
- **Measured on 27 December 2026** with three checks by DeepSeek Flash in omp: 0.12 MB for one of 1 minute, 0.41 MB for
  one of 4 minutes, and 0.54 MB for one that was stopped after 9.
- **A check that the server's end cut off has none.** The check runs again, and that run has one.
