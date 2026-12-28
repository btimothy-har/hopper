---
status: active
areas: [crates/host]
amends: [109]
---

## 119. A leash starts before its program

A leash is the shell that ends a program when the server is gone. It was started after its program, so a server killed
between the two starts left a program that nothing ended and that had no time limit, such as a check. CI on macOS once
found a killed server's programs still there after 20 seconds, which this explains.

- **The leash starts first, and the program tells it whom to end.** Between fork and exec the program writes its own id
  into the leash's pipe. It holds that pipe open itself until its first instruction, so the leash hears the id before it
  can hear that the server is gone. A leash that never hears an id ends by itself.
- **Little is allowed between fork and exec,** which is why decision 109 did not close pipes there. This asks for an id
  and writes a few bytes from the stack: no memory is allocated and no lock is taken.
- **Why not have the server tell the id:** it can be killed between the start and the telling, which is the same gap.

### Measured

- **Measured on 28 December 2026,** on a Mac with 18 processors. In the old order, a server killed while it started
  40 programs left some of them running in 15 of 37 tries, up to 11 at a time. The test makes the moment instead of
  hoping for it: the server dies inside the start, when the program already runs. Time without a leash, and time until
  the program runs, over 5 single starts and 5 rounds of 40 at once:

| | Without a leash, median | At most | Until it runs, median | At most |
| --- | --- | --- | --- | --- |
| One start, old order | 0.7 ms | 1.0 ms | 3.1 ms | 3.8 ms |
| One start, new order | none | none | 1.8 ms | 3.5 ms |
| 40 at once, old order | 0.4 ms | 90 ms | 48 ms | 95 ms |
| 40 at once, old order, without turns | 1.6 ms | 29 ms | 34 ms | 521 ms |
| 40 at once, new order | none | none | 46 ms | 87 ms |

- **The turns of decision 109 made the gap longer at worst,** since a leash could queue behind other starts. Now it is
  the program that waits for its second turn, and it is watched from its start.
