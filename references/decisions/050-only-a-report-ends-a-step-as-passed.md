---
status: active
areas: [crates/domain, crates/server]
---

## 50. Only a report ends a step as passed

A checker that fails, takes too long, says nothing about a criterion or a fix, or finds something without saying what
leaves no report, and the blueprint is held. Whoever lets a step go on without a pass is written on it as `approved`. A
Foreman may approve what an Operator declined and what three looks did not settle. By the owner's decision it may also
let a step pass that no checker could check. It has to say why, and the reason stays on the blueprint.

The same goes for files. When an Operator ends a step with other files than the checker saw, it is checked again. On a
real model one rewrote a parser that way, and the step had passed unseen.

What the last build step is checked against, the whole change, is settled when the blueprint is filed. Asked at the
check, git would find no change left in a branch that was merged by then. A Job's first blueprint counts from the commit
its branch started from, so work done before the blueprint is seen too. A later blueprint counts from the files that the
last finished one's checker saw, since a squash merge or an old base would bring the earlier work back in.
