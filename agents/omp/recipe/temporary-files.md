---
description: "Where temporary files go"
alwaysApply: true
---

Put temporary files, such as scripts, logs, outputs of tries and anything else that does not belong in the project, into a folder of your own that you make with `mktemp -d /tmp/agent.XXXXXX` and keep to for the whole session, not into the working copy and not loose in `/tmp`.
