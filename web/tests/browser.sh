#!/bin/sh
# Starts the browser of a test, and ends it when the test's own process has gone. A browser ends by itself when nobody
# talks to it any more, but not always one that was still starting.
#
# HOPPER_TEST_BROWSER is its program, and HOPPER_TEST_WORKER the process that asked for it.

of() {
  ps -o "$1=" -p "$browser" | tr -d ' '
}

# Every second, since the browser needs the pipes from the test for itself.
watch() {
  while [ "$(of ppid)" = "$HOPPER_TEST_WORKER" ]; do sleep 1; done
  # Its number may be another program's by now.
  [ "$(of lstart)" != "$started" ] || kill -s KILL "$browser"
}

# The browser takes this process over, and with it the number and the time it was started.
browser=$$
started=$(of lstart)
[ "$(of ppid)" = "$HOPPER_TEST_WORKER" ] || exit 1
# Started twice removed, so that who ends every descendant of the test does not end this.
(watch </dev/null >/dev/null 2>&1 3<&- 4>&- &)
exec "$HOPPER_TEST_BROWSER" "$@"
