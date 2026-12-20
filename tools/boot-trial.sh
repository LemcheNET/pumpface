#!/bin/bash
# Set the panel's EDID from boot: first for one boot only, then for good.
#
#   boot-trial.sh disk       show whether the encrypted disks may ask for their passphrase
#   boot-trial.sh prepare    make a separate boot entry and select it for the next boot only
#   boot-trial.sh show       after a restart: check the result and start pumpface
#   boot-trial.sh undo       remove everything that prepare made
#   boot-trial.sh permanent  put the EDID in the normal boot, and remove the trial
#   boot-trial.sh remove     take the EDID out of the normal boot again
#
# It never restarts the computer. Only permanent and remove change the normal boot files.
set -euo pipefail
export LC_ALL=C

OUTPUT=DP-3
ENTRY=pumpface-test
MARK='# made by pumpface boot-trial.sh'
PROJECT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SOURCE=$PROJECT/local/corsair-link-lcd.bin
SHA256=5ebed0d3cdcac760625faa5c6eff86cbd05575324c66a2a2b325995ab1ab8fd5
NAME=edid/corsair-link-lcd.bin
FIRMWARE=/usr/lib/firmware/$NAME
IMAGE=/boot/pumpface-test.img
MENU=/boot/grub/custom.cfg
PERMANENT=/etc/dracut.conf.d/92-pumpface.conf
DEFAULTS=/etc/default/grub.d/pumpface.cfg
GRUB_CFG=/boot/grub/grub.cfg
ARGUMENT="drm.edid_firmware=$OUTPUT:$NAME"
# Built next to the files in use, then swapped in.
NEW_IMAGE=/boot/pumpface-new.img
NEW_CFG=/boot/grub/pumpface-new.cfg

say() { printf '%s\n' "$*"; }
stop() { printf 'STOPPED: %s\n' "$*" >&2; exit 1; }

# Reads a LUKS2 header as JSON. Says how the disk can be unlocked, without printing any key material.
# Ends with 0 if a changed boot should unlock by itself, 3 if it may ask, 4 if there is no way in.
explain_disk() {
  python3 -I -c '
import json, sys
header = json.load(sys.stdin)
tokens = header.get("tokens", {}).values()
claimed = {slot for t in tokens for slot in t.get("keyslots", [])}
tpm = [t for t in tokens if t.get("type") == "systemd-tpm2"]
recovery = any(t.get("type") == "systemd-recovery" for t in tokens)
passphrase = bool(set(header.get("keyslots", {})) - claimed)
pcrs = {int(p) for t in tpm for p in t.get("tpm2-pcrs", []) + t.get("tpm2_pubkey_pcrs", [])}
lock = any(t.get("tpm2_pcrlock") for t in tpm)
ways = (["TPM"] if tpm else []) + (["passphrase or key file"] if passphrase else []) + (["recovery key"] if recovery else [])
print("  unlocks with:     " + (", ".join(ways) or "nothing that is recognised"))
print("  TPM looks at PCR: " + (", ".join(map(str, sorted(pcrs))) or "none") + (" and a pcrlock policy" if lock else ""))
if not (passphrase or recovery):
    print("  DANGER: only the TPM can unlock this disk. Add a recovery key before you change the boot.")
    sys.exit(4)
if tpm and (lock or pcrs - {0, 1, 2, 3, 7}):
    print("  The trial boot will probably ask for the passphrase.")
    sys.exit(3)
print("  The trial boot should unlock this disk as usual.")
'
}

disk() {
  local name device _ options result worst=0 found=
  sudo -v || stop "no sudo"
  while read -r name device _ options; do
    [[ $name != \#* && $options == *tpm2-device* ]] || continue
    found=1
    device=${device/#UUID=//dev/disk/by-uuid/}
    say "$name"
    result=0
    sudo cryptsetup luksDump --dump-json-metadata "$device" | explain_disk || result=$?
    ((result == 0 || result == 3 || result == 4)) || stop "cannot read the header of $name"
    ((result > worst)) && worst=$result
  done < /etc/crypttab
  [[ $found ]] || say "No disk in /etc/crypttab is unlocked by the TPM."
  if ((worst == 4)); then stop "do not go on to prepare"; fi
  say
  say "Have the passphrase or recovery key at hand in any case. To test one now, without changing anything:"
  while read -r name device _ options; do
    [[ $name != \#* && $options == *tpm2-device* ]] || continue
    say "  sudo cryptsetup open --test-passphrase --disable-external-tokens ${device/#UUID=//dev/disk/by-uuid/} && echo CORRECT"
  done < /etc/crypttab
}

remove_trial() {
  local failed='' chosen=''
  chosen=$(sudo grub-editenv /boot/grub/grubenv list) || failed=1
  # Only clear the choice if it is ours.
  if grep -qx "next_entry=$ENTRY" <<< "$chosen"; then
    sudo grub-editenv /boot/grub/grubenv unset next_entry || failed=1
  fi
  if sudo test -e "$MENU"; then
    if sudo grep -qxF "$MARK" "$MENU"; then
      sudo rm -f "$MENU" || failed=1
    else
      say "Left $MENU alone: this script did not make it."
    fi
  fi
  # The second is from the first test on the running system.
  sudo rm -f "$IMAGE" "$(dirname "$FIRMWARE")/pumpface-test.bin" || failed=1
  # The permanent set-up uses the same EDID file.
  if [[ ! -e $PERMANENT ]]; then
    sudo rm -f "$FIRMWARE" || failed=1
    sudo rmdir --ignore-fail-on-non-empty "$(dirname "$FIRMWARE")" 2>/dev/null || true
  fi
  [[ -z $failed ]]
}

undo() {
  sudo -v || stop "no sudo, nothing was changed"
  remove_trial || stop "something could not be removed; see above"
  say "UNDONE: the trial's files are gone, and the next boot is the normal one."
  if grep -q 'drm.edid_firmware=' /proc/cmdline; then
    if [[ -e $PERMANENT ]]; then
      say "The permanent set-up stays. To take it out: $0 remove"
    else
      say "This is still the trial boot. Restart to make the panel an ordinary monitor again."
    fi
  fi
}

# The dracut modules and the early microcode files in an initramfs, one a line, without dates or sizes.
contents() {
  sudo lsinitrd -m "$1" | awk '
    /^dracut modules:/ { modules = 1; next }
    /^=+$/ { modules = 0 }
    modules && NF { print "module " $1 }
    !modules && /^-[rwx-]+ / { print "early " $NF }' | sort
}

prepare() {
  local kernel command chosen modules missing
  kernel=$(uname -r)
  command=$(sed 's/^BOOT_IMAGE=[^ ]* *//' /proc/cmdline)

  # Everything that can be checked without root comes first.
  [[ $EUID -ne 0 ]] || stop "run it as yourself; it asks for sudo when it needs it"
  sha256sum --status -c <<< "$SHA256  $SOURCE" || stop "$SOURCE is missing or is not the tested EDID"
  grep -qa 'iCUE LINK 5' /sys/class/drm/card*-"$OUTPUT"/edid || stop "$OUTPUT is not the Corsair panel"
  [[ $command != *drm.edid_firmware=* ]] || stop "this boot already sets an EDID"
  [[ $command =~ ^[A-Za-z0-9\ _=./:,@+-]+$ ]] || stop "the kernel command line has characters GRUB could misread"
  [[ -e /boot/vmlinuz-$kernel && -e /boot/initrd.img-$kernel ]] || stop "the running kernel $kernel is not in /boot"
  (($(df --output=avail -B1M /boot | tail -1) >= 400)) || stop "less than 400 MB free in /boot"
  [[ ! -e $PERMANENT ]] || stop "the permanent set-up is already there"

  cat <<TEXT
This adds three files and selects a boot entry for the next boot only:
  $FIRMWARE
  $IMAGE
  $MENU
Your normal kernel, initramfs and grub.cfg stay as they are.
Have the disk passphrase or recovery key at hand: the trial boot may ask for it.
TEXT
  read -r -p "Type yes to go on: " answer
  [[ $answer == yes ]] || stop "nothing was changed"
  sudo -v || stop "no sudo, nothing was changed"
  if sudo test -e "$MENU" || sudo test -e "$IMAGE"; then stop "$MENU or $IMAGE already exists; nothing was changed"; fi
  sudo grep -q 'custom.cfg' /boot/grub/grub.cfg || stop "grub.cfg does not read custom.cfg; nothing was changed"
  # shellcheck disable=SC2016 # grub.cfg's own variable, not ours
  sudo grep -q 'set default="${next_entry}"' /boot/grub/grub.cfg || stop "grub.cfg has no one-time entry; nothing was changed"
  chosen=$(sudo grub-editenv /boot/grub/grubenv list) || stop "cannot read GRUB's settings; nothing was changed"
  if grep -q '^next_entry=.' <<< "$chosen"; then stop "another one-time entry is already selected; nothing was changed"; fi

  trap 'trap - ERR EXIT; echo "FAILED. Undoing." >&2; remove_trial || echo "Some files are left; run: $0 undo" >&2; exit 1' ERR EXIT
  sudo install -d -m 0755 "$(dirname "$FIRMWARE")"
  sudo install -m 0644 "$SOURCE" "$FIRMWARE"

  say "Building the trial's initramfs. This takes a minute or so."
  sudo dracut --quiet --force --install "$FIRMWARE" "$IMAGE" "$kernel"
  # It must hold the EDID, and every module of the one that is known to start this computer.
  sudo lsinitrd "$IMAGE" "$FIRMWARE" 2>/dev/null | cmp -s - "$SOURCE" || { say "The EDID is not in the new initramfs."; false; }
  modules=$(contents "$IMAGE")
  missing=$(comm -13 <(echo "$modules") <(contents "/boot/initrd.img-$kernel"))
  grep -qx 'module crypt' <<< "$modules" || { say "Cannot read the modules of the new initramfs."; false; }
  [[ -z $missing ]] || { say "The new initramfs lacks: $missing"; false; }

  {
    say "$MARK"
    say "menuentry 'pumpface trial' --id $ENTRY {"
    say "  search --no-floppy --fs-uuid --set=root $(findmnt -no UUID /boot)"
    say "  linux /vmlinuz-$kernel $command $ARGUMENT"
    say "  initrd /$(basename "$IMAGE")"
    say "}"
  } | sudo tee "$MENU" > /dev/null
  sudo grub-script-check "$MENU"
  # Last, so that nothing is selected unless everything above worked.
  sync
  sudo grub-reboot "$ENTRY"
  sudo grub-editenv /boot/grub/grubenv list | grep -qx "next_entry=$ENTRY"
  trap - ERR EXIT

  cat <<TEXT

READY. The next boot is the trial; every boot after it is the normal one.
  1. Save your work and restart.
  2. If the disk asks for its passphrase, type it. If you cannot, switch off and on again:
     that starts the normal entry.
  3. After login, run: $0 show
To change your mind before the restart, run: $0 undo
TEXT
}

write_settings() {
  sudo install -d -m 0755 "$(dirname "$FIRMWARE")" || return 1
  sudo install -m 0644 "$SOURCE" "$FIRMWARE" || return 1
  printf '%s\ninstall_items+=" %s "\n' "$MARK" "$FIRMWARE" | sudo install -m 0644 /dev/stdin "$PERMANENT" || return 1
  # shellcheck disable=SC2016 # expanded by grub-mkconfig
  printf '%s\nGRUB_CMDLINE_LINUX_DEFAULT="$GRUB_CMDLINE_LINUX_DEFAULT %s"\n' "$MARK" "$ARGUMENT" |
    sudo install -m 0644 /dev/stdin "$DEFAULTS"
}

without_argument() { sudo cat "$1" | sed "s| $ARGUMENT||g"; }

# Builds the initramfs and grub.cfg from the settings as they are now, checks them, and only then
# replaces the ones in use. $1 says whether they must set the EDID: yes or no.
rebuild() {
  local want=$1 kernel image missing found answer changes
  kernel=$(uname -r)
  image=/boot/initrd.img-$kernel

  say "Building the new initramfs. This takes a minute or so."
  sudo dracut --quiet --force "$NEW_IMAGE" "$kernel" || return 1
  missing=$(comm -13 <(contents "$NEW_IMAGE") <(contents "$image"))
  for found in "$NEW_IMAGE" "$image"; do
    grep -qx 'module crypt' <<< "$(contents "$found")" || { say "Cannot read the modules in $found."; return 1; }
  done
  [[ -z $missing ]] || { say "The new initramfs lacks: $missing"; return 1; }
  found=no
  if sudo lsinitrd "$NEW_IMAGE" "$FIRMWARE" 2>/dev/null | cmp -s - "$SOURCE"; then found=yes; fi
  [[ $found == "$want" ]] || { say "EDID in the new initramfs: expected $want, got $found"; return 1; }

  say "Building the new grub.cfg."
  sudo grub-mkconfig -o "$NEW_CFG" > /dev/null 2>&1 || { say "grub-mkconfig failed."; return 1; }
  sudo grub-script-check "$NEW_CFG" || return 1
  # The first entry is the one that starts by itself.
  found=no
  if sudo grep -m1 -E '^[[:space:]]*linux[[:space:]]' "$NEW_CFG" | grep -qF " $ARGUMENT"; then found=yes; fi
  [[ $found == "$want" ]] || { say "EDID in the normal boot entry: expected $want, got $found"; return 1; }
  changes=$(diff <(without_argument "$GRUB_CFG") <(without_argument "$NEW_CFG") || true)
  if [[ -n $changes ]]; then
    say "The new grub.cfg also differs in ways that have nothing to do with the panel:"
    say "$changes"
    read -r -p "Type yes to accept these as well: " answer
    [[ $answer == yes ]] || return 1
  fi

  # Any mix of old and new starts the computer, so a power cut between these two does no harm.
  sudo mv -f "$NEW_IMAGE" "$image" || return 1
  sudo mv -f "$NEW_CFG" "$GRUB_CFG" || return 1
  sync
}

# What permanent and remove have in common before they change anything.
ready_to_rebuild() {
  local kernel answer file
  kernel=$(uname -r)
  [[ $EUID -ne 0 ]] || stop "run it as yourself; it asks for sudo when it needs it"
  sha256sum --status -c <<< "$SHA256  $SOURCE" || stop "$SOURCE is missing or is not the tested EDID"
  [[ $(readlink /boot/vmlinuz) == "vmlinuz-$kernel" ]] || stop "a different kernel is installed than the one running; restart first"
  [[ -e /boot/initrd.img-$kernel ]] || stop "the running kernel $kernel has no initramfs in /boot"
  (($(df --output=avail -B1M /boot | tail -1) >= 400)) || stop "less than 400 MB free in /boot"
  read -r -p "Type yes to go on: " answer
  [[ $answer == yes ]] || stop "nothing was changed"
  sudo -v || stop "no sudo, nothing was changed"
  for file in "$PERMANENT" "$DEFAULTS"; do
    if [[ -e $file ]] && ! grep -qxF "$MARK" "$file"; then stop "$file is not from this script; nothing was changed"; fi
  done
}

permanent() {
  [[ ! -e $PERMANENT && ! -e $DEFAULTS ]] || stop "it is already permanent"
  grep -qa 'iCUE LINK 5' /sys/class/drm/card*-"$OUTPUT"/edid || stop "$OUTPUT is not the Corsair panel"
  cat <<TEXT
This puts the panel's EDID in your normal boot:
  $FIRMWARE, $PERMANENT and $DEFAULTS are added
  /boot/initrd.img-$(uname -r) and $GRUB_CFG are replaced, once the new ones have been checked
The initramfs of every other kernel stays as it is. The trial's files are removed.
TEXT
  ready_to_rebuild
  trap 'trap - EXIT; echo "FAILED. Undoing." >&2; sudo rm -f "$NEW_IMAGE" "$NEW_CFG" "$PERMANENT" "$DEFAULTS"; echo "The settings are gone again. If it failed while replacing files, the computer still starts." >&2; exit 1' EXIT
  write_settings || exit 1
  rebuild yes || exit 1
  trap - EXIT
  remove_trial || say "Some of the trial's files are left; they do no harm."
  cat <<TEXT

DONE. From the next restart the panel is never part of the desktop.
Until pumpface starts by itself, run this after each login: $0 show
To take it back: $0 remove
TEXT
}

remove() {
  [[ -e $PERMANENT || -e $DEFAULTS ]] || stop "it is not permanent, so there is nothing to remove"
  cat <<TEXT
This takes the panel's EDID out of your normal boot:
  $PERMANENT, $DEFAULTS and $FIRMWARE are removed
  /boot/initrd.img-$(uname -r) and $GRUB_CFG are replaced, once the new ones have been checked
TEXT
  ready_to_rebuild
  trap 'trap - EXIT; echo "FAILED. The panel stays as it was." >&2; sudo rm -f "$NEW_IMAGE" "$NEW_CFG"; write_settings; exit 1' EXIT
  sudo rm -f "$PERMANENT" "$DEFAULTS" || exit 1
  rebuild no || exit 1
  trap - EXIT
  remove_trial || say "Some files are left in $(dirname "$FIRMWARE"); they do no harm."
  say
  say "DONE. After the next restart the panel is an ordinary monitor."
}

show() {
  local param status=0 errors program drawing=0
  param=$(tr -d '\0\n' < /sys/module/drm/parameters/edid_firmware)
  grep -q 'drm.edid_firmware=' /proc/cmdline || stop "this boot does not set the panel's EDID"
  check() { if [[ $2 == "$3" ]]; then say "OK    $1"; else say "WRONG $1: expected $3, got ${2:-nothing}"; status=1; fi; }
  check "the kernel uses the panel's new EDID" "$param" "$OUTPUT:$NAME"
  # Through a pipe: cmp trusts the file size, and the kernel does not report a real one here.
  check "the EDID reached the panel's connector" "$(cat /sys/class/drm/card*-"$OUTPUT"/edid | cmp -s - "$SOURCE" && echo yes || echo no)" yes
  for program in pumpfaced pumpface-broker; do
    [[ -x $PROJECT/target/release/$program ]] || stop "build first: cargo build --release"
    ! pgrep -x "$program" > /dev/null || stop "$program is already running"
  done
  check "KWin offers the panel for lease" "$("$PROJECT/target/release/pumpface-broker" --list | cut -f1 | grep -x "$OUTPUT" || echo no)" "$OUTPUT"
  ((status == 0)) || stop "the panel is not ready; pumpface was not started"

  # Transient units: they end at logout, and nothing is installed.
  systemd-run --user --quiet --collect --unit=pumpface-trial-daemon \
    "$PROJECT/target/release/pumpfaced" --layout "$PROJECT/layouts/quantum.yaml"
  systemd-run --user --quiet --collect --unit=pumpface-trial-broker \
    "$PROJECT/target/release/pumpface-broker"
  for _ in {1..50}; do
    drawing=$(journalctl --user -b -u pumpface-trial-daemon --no-pager | grep -c 'drawing on the panel' || true)
    ((drawing == 0)) || break
    sleep 0.2
  done
  check "pumpface draws on the panel" "$( ((drawing > 0)) && echo yes || echo no)" yes
  # The link is set up with the first picture, so give the kernel a moment to complain.
  sleep 3
  errors=$(journalctl -k -b --no-pager | grep -c 'enabling link .* failed' || true)
  check "display link errors since boot" "$errors" 0
  say
  if ((status == 0)); then
    say "Look at the panel: does it show the clock and your readings, without touching the cable?"
  else
    say "Not everything worked. The log: journalctl --user -b -u 'pumpface-trial-*'"
  fi
  say "To stop it: systemctl --user stop pumpface-trial-broker pumpface-trial-daemon"
  return "$status"
}

case ${1-} in
  disk | prepare | show | undo | permanent | remove) "$1" ;;
  *) sed -n '2,11s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; exit 2 ;;
esac
