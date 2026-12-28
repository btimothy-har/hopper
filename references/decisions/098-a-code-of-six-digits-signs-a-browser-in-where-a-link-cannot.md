---
status: active
areas: [crates/domain, crates/server, crates/hopper]
---

## 98. A code of six digits signs a browser in where a link cannot reach it

A link opens in whichever browser the phone picks, and inside another app that is the wrong one. So `hopper code` prints
six digits to type or paste into the sign-in page that is already open. Six digits and five minutes are the owner's
choice.

- **The fifth wrong try ends a code,** whoever made the tries: behind a proxy everybody looks the same. At most one code
  is open, since a new one ends the last, and only the person's key makes one. So guessing has at most 5 chances in
  1,000,000 for each code made, which is 1 in 200,000. Slowing the tries as well would not change that number.
- **What that costs:** who can reach the page can end a code by guessing. They cannot end a link, so the person still
  gets in.
- **A code is a short name for a link's row.** Both are used up by the same write, in one transaction. The code's row
  has only its hash and its wrong tries. The hash keeps the digits out of sight, and no more: a million are soon tried
  by whoever can read the store.
- **A command of its own,** because it needs no address, and `hopper web` would otherwise open a code that nobody sees
  and end the one that somebody is typing.
- **Links keep their ten minutes.** Nobody guesses 256 random bits, so a shorter life would only be a nuisance.
- **A page from elsewhere** in a browser cannot try a code. The request has to come from Hopper's own page, like every
  write of a browser, and that is checked before a try is counted. So such a page cannot end a code either. A program on
  the machine can send what it likes, and has the same five tries.
- **What that leaves out:** over plain HTTP under a name that is not this machine's, behind a proxy that also rewrites
  `Host` or drops the port, writes and codes are refused. Nothing in such a request tells Hopper's page from a
  neighbour's. Trusting `X-Forwarded-Host` there would let in a page that points its own name at the proxy. A link still
  signs in, to read. Decision 24 has the check.
- **A link's token stands behind a `#`,** as `/sign-in#t=…`, which a browser sends to nobody. So no proxy has it in its
  log. The page that the link opens takes it out of the address and hands it in. Opening a link uses nothing up, so a
  program that previews it does no harm. Handing one in needs no check of the page: nobody guesses its 256 random bits.
- **A try that does not work always gets the same answer,** whether the code is wrong, used, too old or was never made.
  What cannot be a code, such as five digits, is said to be that and is no try.
