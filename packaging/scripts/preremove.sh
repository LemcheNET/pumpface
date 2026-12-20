#!/bin/sh
# Stop the service before its program goes away, but not on an upgrade.
set -e
if [ "$1" = remove ] && [ -d /run/systemd/system ]; then
  systemctl disable --now pumpfaced.service || true
  systemctl --global disable pumpface-greeter.service || true
fi
exit 0
