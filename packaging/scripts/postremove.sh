#!/bin/sh
# The layouts and pictures in /var/lib/pumpface-layout are the user's. The group stays too: its number
# must not go to something else.
set -e
if [ "$1" = purge ] && [ -d /var/lib/pumpface-layout ]; then
  echo "pumpface: your layouts are still in /var/lib/pumpface-layout."
fi
if [ -d /run/systemd/system ]; then systemctl daemon-reload || true; fi
exit 0
