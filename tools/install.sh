#!/bin/bash
# Install pumpface from this checkout, for development. Everyone else uses the package and pumpface-setup.
#
#   install.sh install [layout.yaml]  build, install and start (also to update)
#   install.sh status                 show whether it runs and draws
#   install.sh uninstall              stop it and remove everything except your layout
set -euo pipefail
export LC_ALL=C

PROJECT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
BIN=/usr/local/bin
# Its members may hand over the panel.
GROUP=pumpface
LAYOUT=/var/lib/pumpface-layout/layout.yaml
DAEMON_UNIT=/etc/systemd/system/pumpfaced.service
BROKER_UNIT=/etc/systemd/user/pumpface-broker.service
GREETER_UNIT=/etc/systemd/user/pumpface-greeter.service
# The Conky dashboard that showed on the panel before pumpface. Hidden=true keeps it from starting.
OLD_DASHBOARD=${XDG_CONFIG_HOME:-$HOME/.config}/autostart/lcd-dashboard.desktop

say() { printf '%s\n' "$*"; }
stop() { printf 'STOPPED: %s\n' "$*" >&2; exit 1; }

# The log of the daemon since it last started. $1 is the text to wait for, $2 the seconds to wait.
daemon_says() {
  local run tries=$(($2 * 5))
  while ((tries-- > 0)); do
    run=$(systemctl show -p InvocationID --value pumpfaced.service)
    if [[ -n $run ]] && sudo journalctl --no-pager -o cat "_SYSTEMD_INVOCATION_ID=$run" | grep -qF "$1"; then return 0; fi
    sleep 0.2
  done
  return 1
}

unit() { sed "s|/usr/bin/|$BIN/|" "$PROJECT/packaging/$1"; }

# Whether this user's background services are in the group yet. They get their groups when their manager
# starts, which can be long before this login.
session_has_group() {
  local manager number
  manager=$(systemctl show -p MainPID --value "user@$(id -u).service")
  number=$(getent group "$GROUP" | cut -d: -f3)
  grep -qE "^Groups:(.*[[:space:]])?$number([[:space:]]|\$)" "/proc/$manager/status"
}

is_member() { id -nG "$1" | tr ' ' '\n' | grep -qx "$GROUP"; }

take_out() {
  if [[ -e $OLD_DASHBOARD ]]; then sed -i '/^Hidden=true$/d' "$OLD_DASHBOARD"; fi
  systemctl --user disable --now pumpface-broker.service 2>/dev/null || true
  sudo systemctl --global disable pumpface-greeter.service 2>/dev/null || true
  sudo systemctl disable --now pumpfaced.service 2>/dev/null || true
  sudo rm -f "$DAEMON_UNIT" "$BROKER_UNIT" "$GREETER_UNIT" "$BIN/pumpfaced" "$BIN/pumpface-broker"
  sudo systemctl daemon-reload
  systemctl --user daemon-reload
}

install_all() {
  local source=${1:-$PROJECT/layouts/quantum.yaml} check user answer greeter=on
  [[ $EUID -ne 0 ]] || stop "run it as yourself; it asks for sudo when it needs it"
  [[ ! -e /usr/bin/pumpfaced ]] || stop "the pumpface package is installed; remove it first"

  say "Building."
  (cd "$PROJECT" && cargo build --quiet --release --locked -p pumpfaced -p pumpface-broker)
  # The layout that will be shown must be one the daemon accepts.
  if [[ -e $LAYOUT ]]; then source=$LAYOUT; fi
  check=$(mktemp -d)
  "$PROJECT/target/release/pumpfaced" --layout "$source" --picture "$check/picture.png" || { rm -r "$check"; stop "the layout cannot be shown"; }
  rm -r "$check"

  # Whoever turned the login screen's part off wants it to stay off.
  if [[ -e $GREETER_UNIT && $(systemctl --global is-enabled pumpface-greeter.service 2>/dev/null) != enabled ]]; then greeter=off; fi
  cat <<TEXT
This installs pumpface and starts it now and at every boot:
  $BIN/pumpfaced, $BIN/pumpface-broker
  $DAEMON_UNIT
  $BROKER_UNIT
  $GREETER_UNIT, for the login screen$([[ $greeter == on ]] || echo " (stays turned off)"); SDDM's settings are not changed
  the group $GROUP, with you and the login screen in it
  $LAYOUT, yours to edit$([[ ! -e $LAYOUT ]] || echo " (kept as it is)")
$([[ ! -e $OLD_DASHBOARD ]] || echo "It also keeps the old Conky dashboard from starting at login.")
TEXT
  read -r -p "Type yes to go on: " answer
  [[ $answer == yes ]] || stop "nothing was changed"
  sudo -v || stop "no sudo, nothing was changed"

  trap 'trap - EXIT; echo "FAILED. The log of the daemon:" >&2; sudo journalctl -u pumpfaced.service -n 15 --no-pager -o cat >&2 || true; take_out; echo "Removed again. Start it by hand with tools/boot-trial.sh show" >&2; exit 1' EXIT
  # The copies that boot-trial.sh started.
  systemctl --user stop pumpface-trial-broker.service pumpface-trial-daemon.service 2>/dev/null || true
  sudo install -m 0755 "$PROJECT/target/release/pumpfaced" "$PROJECT/target/release/pumpface-broker" "$BIN/"
  if [[ ! -e $LAYOUT ]]; then
    sudo install -d -o "$(id -u)" -g "$(id -g)" -m 0755 "$(dirname "$LAYOUT")"
    install -m 0644 "$source" "$LAYOUT"
  fi
  sudo systemd-sysusers "$PROJECT/packaging/pumpface.sysusers"
  # You, and the login screen.
  for user in "$(id -un)" sddm; do
    if id -u "$user" > /dev/null 2>&1 && ! is_member "$user"; then sudo usermod -aG "$GROUP" "$user"; fi
  done
  unit pumpfaced.service | sudo install -D -m 0644 /dev/stdin "$DAEMON_UNIT"
  unit pumpface-broker.service | sudo install -D -m 0644 /dev/stdin "$BROKER_UNIT"
  unit pumpface-greeter.service | sudo install -D -m 0644 /dev/stdin "$GREETER_UNIT"

  sudo systemctl daemon-reload
  sudo systemctl enable --quiet pumpfaced.service
  sudo systemctl restart pumpfaced.service
  daemon_says "waiting for the panel" 10 || exit 1
  systemctl --user daemon-reload
  systemctl --user reenable --quiet pumpface-broker.service
  systemctl --user restart pumpface-broker.service
  if session_has_group; then daemon_says "drawing on the panel" 15 || exit 1; fi
  if [[ $greeter == on ]]; then sudo systemctl --global enable --quiet pumpface-greeter.service; fi
  if [[ -e $OLD_DASHBOARD ]] && ! grep -qx 'Hidden=true' "$OLD_DASHBOARD"; then
    # The leading line break: the file may not end with one.
    printf '\nHidden=true\n' >> "$OLD_DASHBOARD"
  fi
  trap - EXIT
  say
  if session_has_group; then
    say "DONE. pumpface draws on the panel, and starts by itself from now on."
  else
    say "READY. Restart the computer once: until then your session is not in the group $GROUP."
  fi
  say "Your layout: $LAYOUT (the panel follows when you save it)"
}

status() {
  local ok=0
  if systemctl --quiet is-active pumpfaced.service; then say "OK    the daemon runs"; else say "WRONG the daemon does not run"; ok=1; fi
  if systemctl --user --quiet is-active pumpface-broker.service; then say "OK    the broker runs"; else say "WRONG the broker does not run"; ok=1; fi
  if [[ $(systemctl --global is-enabled pumpface-greeter.service 2>/dev/null) == enabled ]]; then say "OK    the login screen's broker is enabled"; else say "OFF   the login screen's broker; to turn it on: sudo systemctl --global enable pumpface-greeter.service"; fi
  say "The login screen's broker since the computer started:"
  journalctl -b "_UID=$(id -u sddm)" -t pumpface-broker --no-pager -o short | grep -v 'Could not find wayland compositor' | tail -n 4 || true
  say "The latest from each of the others:"
  journalctl -b -u pumpfaced.service -n 3 --no-pager -o short || true
  journalctl --user -b -u pumpface-broker.service -n 3 --no-pager -o short || true
  return "$ok"
}

uninstall() {
  local answer
  read -r -p "Stop pumpface and remove it? Your layout is kept. Type yes to go on: " answer
  [[ $answer == yes ]] || stop "nothing was changed"
  sudo -v || stop "no sudo, nothing was changed"
  take_out
  say "DONE. Your layout is still in $(dirname "$LAYOUT")."
}

case ${1-} in
  install) install_all "${2-}" ;;
  status | uninstall) "$1" ;;
  *) sed -n '2,6s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; exit 2 ;;
esac
