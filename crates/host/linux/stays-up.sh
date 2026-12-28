#!/usr/bin/env bash
# Installs Hopper for real and shows that its server starts with nobody logged in. For CI's job on a runner of GitHub's,
# which is thrown away afterwards, and for nothing else. It takes the built program.
#
# A restart of logind with the user's services stopped is the nearest to a boot there is here. It is not a reboot.
set -euo pipefail

if [[ ${GITHUB_ACTIONS:-} != true || ${RUNNER_ENVIRONMENT:-} != github-hosted || $(uname -s) != Linux ]]; then
  echo "stays-up.sh: not run. It installs Hopper for this account, changes its lingering and restarts logind, so it" \
    "runs only on a Linux runner of GitHub's, which is thrown away." >&2
  exit 1
fi

built=$(realpath "$1")
user=$(id -un)
uid=$(id -u)
health=http://127.0.0.1:7430/api/v1/health
export XDG_RUNTIME_DIR=/run/user/$uid

fail() {
  echo "stays-up: $*" >&2
  loginctl list-sessions >&2 || true
  systemctl status "user@$uid" --no-pager >&2 || true
  sudo journalctl -n 80 --no-pager -u "user@$uid" -u systemd-logind >&2 || true
  sudo journalctl -n 40 --no-pager "_SYSTEMD_USER_UNIT=hopper.service" >&2 || true
  exit 1
}

# Asks up to 60 seconds long.
wait_for() {
  for _ in $(seq 300); do
    "$@" >/dev/null 2>&1 && return
    sleep 0.2
  done
  fail "gave up waiting for: $*"
}

lingering() {
  [[ $(loginctl show-user "$uid" --property=Linger --value 2>/dev/null) == yes ]]
}

# A user's manager that runs without lingering, as for somebody who is logged in.
sudo loginctl disable-linger "$user"
sudo systemctl start "user@$uid"
wait_for systemctl --user show-environment
! lingering || fail "lingering is still on before the install"

said=$(env -u DISPLAY -u WAYLAND_DISPLAY "$built" install) || fail "the install failed"
echo "$said"
grep -q 'hopper code' <<<"$said" || fail "the install does not say how to get in from another device"

command="sudo loginctl enable-linger $user"
if lingering; then
  echo "stays-up: THE RUNNER LET THE INSTALL TURN LINGERING ON"
  ! grep -qF "$command" <<<"$said" || fail "it names the command although lingering is on"
else
  echo "stays-up: THE RUNNER REFUSED, so the install has to end with the one command"
  [[ $(tail -n 1 <<<"$said") == "  $command" ]] || fail "the install does not end with: $command"
  $command
  lingering || fail "the command did not turn lingering on"
fi

sudo systemctl stop "user@$uid"
! curl -fsS "$health" >/dev/null 2>&1 || fail "the server still answers with the user's manager stopped"
sudo systemctl restart systemd-logind
wait_for curl -fsS "$health"
# Newer systemd lists the user's manager as a session too, of the class `manager`, which is nobody's login.
sessions=$(loginctl list-sessions --no-legend | awk -v user="$user" '$3 == user && $6 !~ /^manager/')
[[ -z $sessions ]] || fail "somebody is logged in as $user, so this shows nothing: $sessions"
echo "stays-up: the server answers with nobody logged in"

wait_for systemctl --user show-environment
said=$("$HOME/.local/bin/hopper" uninstall) || fail "uninstall failed"
echo "$said"
grep -q 'Lingering stays on' <<<"$said" || fail "uninstall does not say that lingering stays on"
lingering || fail "uninstall turned lingering off"
