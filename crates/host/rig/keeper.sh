#!/bin/sh
# Ends what a test started once the test is over, however that came about: a core goes on without the one who started
# it, and a test that is killed has no time to stop it.
#
#   keeper.sh CORE FOLDER... [-- FOLDER...]
#
# CORE is the program that keeps terminals, or empty for a test without one. It is started and stopped in this
# script's environment. All the FOLDERs are the test's. Those before `--` are removed at the end.
#
# A test may have a core that it did not tell of: one that a test without a CORE started all the same, or a second one
# beside its own. Each is stopped too, when what holds its terminals has its socket in the FOLDERs.
#
# It says `ready`, and then reads what the test says, a line each:
#
#   server PID   this server of the test runs now
#   program PID  this command of Hopper runs now, such as `hopper install`. Without a PID, none does
#   done         the test has stopped its servers
#
# When the test ends without `done`, the pipe closes. At the end it says `stopped`, unless the core did not stop.
#
# It starts nothing and removes nothing unless HOME, the core's state and HOPPER_HOME are in the FOLDERs, and the core's
# name is not the person's. That holds without a CORE too, because an `uninstall` talks to whichever it finds. `apart.rs`
# builds such an environment.
#
# Nobody who ends the test may end this with it. Some end a process group, so whoever starts this puts it in one of its
# own. Others, such as pnpm, end every descendant, so the script goes on in the background and what was started ends.

# In a process of its own, since a test that is gone reads nothing, and writing to it would end the script.
say() {
  (echo "$1") 2>/dev/null
}

# Whether the program that holds this core's terminals runs. Its socket is in this core's own folder, and a killed one
# leaves that behind.
held() {
  beside=${HC_SOCKET:-$XDG_RUNTIME_DIR/herdr-core/$HC_SESSION.sock}
  for socket in "${beside%.sock}".holder.*.sock; do
    [ -e "$socket" ] || continue
    case $(ps -axww -o command=) in
      *"$socket"*) return 0 ;;
    esac
  done
  return 1
}

# Whether these processes end. A core lets go of its socket before its own process is over.
ended() {
  for pid; do
    for _ in $(seq 600); do
      case $(ps -o stat= -p "$pid") in '' | Z*) continue 2 ;; esac
      sleep 0.1
    done
    return 1
  done
}

# Has nothing left that serves the terminals, or that could: while a core restarts there is none to stop, and what holds
# its terminals starts one a few seconds later. So a core has to be found and stopped, and then neither may be there.
stop() {
  found=
  ran=
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    # Says the process ids of the one that runs. Where there is none it starts one, which takes over the terminals that
    # are held, and ends them when it is stopped.
    [ -n "$found" ] ||
      ran="$ran $("$core" server start --json </dev/null 2>/dev/null | grep -o '"pid":[0-9]*' | cut -d: -f2)"
    case $("$core" server stop --json 2>/dev/null) in
      *'"stopped":true'*) found=yes ;;
      *'"stopped":false'*)
        if [ -n "$found" ] && ! held; then
          # shellcheck disable=SC2086 # One word for each.
          ended $ran
          return
        fi
        found=
        ;;
      # It is restarting.
      *) sleep 0.2 ;;
    esac
  done
  return 1
}

# The command line of what holds the terminals on this socket, however it spells the path.
holder_of() {
  ps -axww -o command= | while IFS= read -r line; do
    held_on=${line#*" hold --socket "}
    [ "$held_on" != "$line" ] && [ "$held_on" -ef "$1" ] || continue
    printf '%s\n' "$line"
    break
  done
}

# Stops every core whose terminals are still held on a socket in the FOLDERs, whatever this script was told. The sockets
# are looked for in the FOLDERs and nowhere else, without following a link, so none of another core can come up. Its
# program is the one that holds them, and it is handed the path of its socket as it was found.
stop_the_rest() {
  for own; do
    [ "$own" != -- ] && [ -n "$own" ] || continue
    while IFS= read -r there <&3; do
      [ -n "$there" ] || continue
      line=$(holder_of "$there")
      program=${line%%" hold --socket "*}
      socket=${there%.holder.*.sock}.sock
      [ -n "$line" ] && [ -x "$program" ] && [ ! -L "$socket" ] || continue
      name=${socket##*/}
      (
        core=$program
        export HC_SOCKET="$socket" HC_SESSION="${name%.sock}"
        stop
      ) </dev/null || stopped=
    done 3<<FOUND
$(find -H "$own" -name '*.holder.*.sock' ! -type l 2>/dev/null)
FOUND
  done
}

finish() {
  # First the server, which would start a core that is gone. Its number may be another program's by now.
  if [ -n "$server" ]; then
    case $(ps -ww -o command= -p "$server") in
      *" serve") kill -s KILL "$server" ;;
    esac
  fi
  # An install goes on without its test, and only once it has ended is all there that has to go. Each of its own waits
  # has an end, and this one is longer.
  if [ -n "$program" ]; then
    for _ in $(seq 600); do
      kill -s 0 "$program" 2>/dev/null || break
      sleep 0.2
    done
  fi
  # One that was installed is the login service's, which would start it again.
  if [ -x "$HOPPER_HOME/bin/hopper" ]; then
    "$HOPPER_HOME/bin/hopper" uninstall --stop-agents >/dev/null
  fi
  stopped=stopped
  if [ -n "$core" ]; then
    stop || stopped=
  fi
  stop_the_rest "$@"
  # What comes after `--` is the test's too, but not removed here.
  kept=
  for each; do
    shift
    [ "$each" != -- ] || kept=yes
    [ -n "$kept" ] || set -- "$@" "$each"
  done
  # What has just ended may still have written a file meanwhile.
  for _ in 1 2 3 4 5; do
    rm -rf "$@" 2>/dev/null && break
    sleep 0.2
  done
  [ -z "$stopped" ] || say stopped
}

keep() {
  core=$1
  shift
  server=
  program=
  if [ -n "$core" ] && ! "$core" server start </dev/null >/dev/null; then
    finish "$@" >/dev/null
    return
  fi
  say ready
  while read -r what pid; do
    case $what in
      server) server=$pid ;;
      program) program=$pid ;;
      done)
        server=
        program=
        break
        ;;
    esac
  done
  finish "$@"
}

refuse() {
  echo "keeper.sh: $1, so this could stop what is the person's. Start it through \`Keeper\` with an environment of the" \
    "test's own, as crates/host/rig/src/apart.rs builds it" >&2
  exit 1
}

# Whether this folder is one of the others or in one, wherever links lead. A folder that is not there is in none.
inside() {
  case $1 in /*) ;; *) return 1 ;; esac
  path=$(cd "$1" 2>/dev/null && pwd -P) || return 1
  shift
  for own; do
    [ "$own" != -- ] || continue
    own=$(cd "$own" 2>/dev/null && pwd -P) || continue
    case $path/ in "${own%/}"/*) return 0 ;; esac
  done
  return 1
}

# apart CORE FOLDER...
apart() {
  shift
  [ $# -gt 0 ] || refuse 'it was given no folder of the test'
  inside "$HOPPER_HOME" "$@" || refuse "HOPPER_HOME is missing or outside of the test's folders"
  inside "$HOME" "$@" || refuse "HOME is missing or outside of the test's folders"
  inside "$XDG_STATE_HOME" "$@" || refuse "XDG_STATE_HOME is missing or outside of the test's folders"
  [ -z "$HC_SOCKET" ] || refuse 'HC_SOCKET is set'
  case $HC_SESSION in '' | default | */*) refuse "HC_SESSION is not a name of the test's own" ;; esac
  inside "$XDG_RUNTIME_DIR" "$@" && return
  # On Linux it may be the person's, for systemd. The core's name then has to be the test's.
  [ "$(uname -s)" = Linux ] && [ -n "$XDG_RUNTIME_DIR" ] && [ "$HC_SESSION" = "${1##*/}" ] ||
    refuse "XDG_RUNTIME_DIR is missing or outside of the test's folders"
}

apart "$@"

# A shell gives what it puts in the background no input, unless it is told which.
exec 3<&0
keep "$@" <&3 3<&- &
