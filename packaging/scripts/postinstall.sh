#!/bin/sh
# Use the new version at once if pumpface was turned on before. A first install starts nothing.
set -e
# The group pumpface.
systemd-sysusers pumpface.conf
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload || true
  systemctl try-restart pumpfaced.service || true
fi
if [ ! -e /var/lib/pumpface-layout/layout.yaml ]; then
  echo "pumpface: run pumpface-setup on, as yourself, to show it on the panel."
fi
exit 0
