## 43. Set-up commands for working copies are in `settings.json`

`setup` maps a worksite to a command, such as `{"/work/shop": "pnpm install"}`. It runs in every new working copy. The
command runs on the person's machine with their environment, so only someone who can write their files may set it, and
not every signed-in browser.
