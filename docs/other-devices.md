# Reaching Hopper from another device

Hopper listens only on the machine it runs on, at `http://127.0.0.1:7430` unless you have set another port. To reach it
from a phone or another computer, run something on that machine that passes an HTTPS address on to it, such as a proxy.

**Whoever signs in can have agents run commands on your machine as you.** Unless the address is private, have what
stands in front ask who is there before it lets anybody through to Hopper.

## 1. Put something in front

With a tailnet's own proxy, such as `tailscale serve`, pointing it at Hopper's port is all the proxy needs.

With nginx, these are the lines that pass requests on. Put them in your own `server` block, the one that does HTTPS for
your address:

```nginx
location / {
    proxy_pass http://127.0.0.1:7430;
}
```

The page updates live without any further nginx setting. nginx does refuse uploads over 1 MB unless told otherwise, so
to attach files up to Hopper's limit of 10 MB, also add `client_max_body_size 10m;`.
[Moving a worksite](moving-a-worksite.md) to this machine needs more.

Use HTTPS. Over plain HTTP from another machine, a proxy that changes the host name or the port, as the lines above do,
lets you see pages but not change anything.

## 2. Allow the name

Hopper refuses requests under a host name that you have not allowed. For `https://box.example.net`, do one of these:

- In the web app, from any browser that is signed in (at first, one on Hopper's machine), open **Settings**, then
  **Upkeep**, and add `box.example.net` under **Names**.
- In a terminal on that machine, which works without a screen, run `hopper link https://box.example.net`.

It counts at once. Some proxies, nginx with the lines above among them, hand Hopper `127.0.0.1` as the host name. Hopper
always answers to that, so behind them it answers before you have added anything.

## 3. Sign in

On Hopper's machine, run one of these:

- `hopper code` prints six digits. Open your address on the other device and type them on the sign-in page. A code works
  once, for five minutes, and five wrong tries end it.
- `hopper link https://box.example.net` prints a link. Open it on the other device. It works once, for ten minutes. Its
  secret comes after a `#`, which a browser does not send to the proxy as part of the address.

A code helps when a link would open in the wrong browser, as it can on a phone.

## A Linux machine without a screen

On Linux, a person's services normally stop when they log out and do not start at boot. So `hopper install` turns on
lingering (`loginctl enable-linger`), which keeps Hopper running after you log out and starts it after a reboot.

Where you are not allowed to turn that on yourself, the install still succeeds and ends with the command that an
administrator has to run. `hopper uninstall` leaves lingering on, since other services of yours may need it.
