# The words

| Word | Meaning |
| --- | --- |
| Worksite | A repository, or a folder in one, that tickets belong to |
| Floor | One run of a Foreman over a worksite, which has many over time. Only the code says it: people read "Foreman" |
| Foreman | The agent that files, orders and hands out tickets |
| Job | One piece of work with its own copy of the repository. With a capital, since engines and GitHub have jobs too |
| Operator | The agent in a Job |
| Blueprint | How an Operator does its work: the steps, and what has to hold after each. Not an engine's plan mode |
| Checker | The agent that checks a Job's work |
| Routine | What the person wants the Foreman to do on certain days at a certain time, without asking again |
| Walkthrough | An agent leads the person through its work, one stop at a time. It belongs to a ticket, never changes, and has a number that counts by worksite, shown as `W12` |
| Comment | What somebody says about a place in a walkthrough. The person's wait until they send them |
| Scratchpad | The notes of a worksite's Foremen, kept from one to the next. Each has a number that counts by worksite, shown as `S12` |
| Human | You, on the wire |

You may meet older names in decisions, in the history, and in migrations and their tests:

| Old | Now |
| --- | --- |
| Boathouse | Hopper |
| Dock, Dockmaster | Floor, Foreman |
| Boat, with branches in `boat/`; Skipper | Job, with branches in `job/`; Operator |
| Float plan, plan | Blueprint |
| Place | Worksite |
