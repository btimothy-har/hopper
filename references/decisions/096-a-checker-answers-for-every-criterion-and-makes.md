---
status: active
areas: [crates/domain, crates/engine]
---

## 96. A Checker answers for every criterion, and makes no suggestions

A Checker used to list what must be fixed and what could be better. A criterion that it had not looked at went by in
silence. It now says of each one, and at the last build step of each goal, whether it holds, fails or could not be
checked, and how it knows. Then it lists what else the change breaks. By the owner's decision there are no suggestions.

- **What could not be checked holds the blueprint** when nothing is wrong, and the Foreman is told which criterion and
  what was missing. When something is wrong too, the Operator fixes that first, and the step is checked again.
- **A criterion that fails is one item, however often it fails.** The item keeps the criterion's words. While it is
  open the criterion adds no second one, and once somebody let it pass, it counts as let pass for that step.
- **A break is what worked before and no longer does.** Without that line in the form, DeepSeek put its small remarks
  there, and three good steps out of three went back to the Operator. With it three out of four passed.
- **What was let pass is named in the form of the answer,** where the Checker says what the change breaks, and not in
  the message.
- **The form is explained in the form.** The message says what to check and how, and is the same for every kind of step.
- **Suggestions in a stored blueprint stay readable,** and nobody has to answer them.
