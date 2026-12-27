---
status: active
areas: [crates/server]
amends: [99]
---

## 105. A level of a Job without a model takes Default's

The owner: "if a model is not set just defer to the default? isnt that the safe path?" So a high or low Job takes what
Job default has, field by field, in the order of decision 82, as in 0.1.0. High and low may then run on the same model,
and the owner accepts that.

- **This takes back that part of decision 99.** An upgrade from 0.1.0 changes no Job's model by itself.
- **So nothing is copied in the settings.** Under decision 99 Default was to be copied once into the empty levels, before
  anything had shipped with it. That needed a note that it was done, which had to hold through a restored backup, a
  failed upgrade and a way back to the older version, and a server that would not start when the file could not be
  written. Cases stayed open. The one rule needs none of it.
- **The page says it on the row.** A high or low level without a model names Default's.
