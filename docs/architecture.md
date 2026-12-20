# Architecture

Status: 20 December 2026. Everything exists in a first version. The panel works at the login screen, in
the session and while it is locked. The designer can add, move, resize and
delete widgets, place a background picture, and choose themes, colours and the settings of clocks, dates
and texts. Scales, thresholds and the order of widgets are still edited in the YAML.

## The problem

The panel is an ordinary monitor to Linux. The desktop therefore extends onto it, the mouse can
move into it, and it locks with the session. Existing tools are configured by editing YAML by hand.

pumpface must:

- show the status screen at login, in the session and while it is locked;
- keep the mouse and windows off the panel;
- be designed by dragging widgets onto a canvas, with the result saved as YAML.

## Overview

```mermaid
flowchart LR
  subgraph S["Greeter or desktop session"]
    D["Designer<br/>Kirigami + Rust"]
    B["Lease broker<br/>Rust"]
    K["KWin"]
  end
  subgraph Y["System service, unprivileged user"]
    R["Daemon<br/>Rust"]
    L[("Active layout<br/>YAML + images")]
  end
  H["/sys, /proc,<br/>OpenLinkHub"] --> R
  K -- "DRM lease" --> B
  B -- "lease file descriptor" --> R
  D -- "layout bundle" --> R
  R <--> L
  R --> P["Corsair panel"]
```

The designer runs only in the desktop session. The broker runs in both.

| Part | Job | State |
| :-- | :-- | :-- |
| `core` | Layout format, checks, themes | First version |
| `render` | Layout and readings to an image, for the designer and the daemon | First version |
| `screen` | A layout file ready to draw, with its picture and past readings, for the designer and the daemon | First version |
| `sensors` | Reads `/sys`, `/proc` and OpenLinkHub | First version |
| `panel` | Draws on a leased display; the socket between broker and daemon | First version |
| `daemon` (`pumpfaced`) | Owns the active layout, draws to the panel | First version |
| `broker` (`pumpface-broker`) | Gets the lease from KWin, gets a new one after a handover | First version |
| `designer` | The drag-and-drop editor | First version |

## How the panel is taken from the desktop

A DRM lease gives one program control of one output, while KWin keeps the others.

1. A replacement EDID carries Microsoft's "specialised display" data block, with desktop use off.
   The kernel then sets the connector's `non-desktop` property.
2. KWin leaves a non-desktop output out of the workspace and offers it for lease.
3. The broker requests the lease and passes the file descriptor to the daemon over a Unix socket.

Read from the source of Linux 7.0 and KWin 6.6.7:

| Finding | Consequence |
| :-- | :-- |
| KWin leases only outputs the kernel marks `non-desktop` | The EDID must be replaced |
| KWin revokes the lease when the Wayland client that asked for it goes away | The broker must keep running |
| KWin revokes all leases when it loses the GPU: login, logout, switching virtual terminal | The daemon must expect to lose the lease and get another; the panel may go blank in between |
| The SDDM greeter can run on `kwin_wayland`, as Kubuntu 26.04 sets it up | The same method should work at the login screen |

On a system that loads the GPU driver early, the EDID file must be in the initramfs as well. The
kernel parameter `drm.edid_firmware` names the connector, so it must change if the cable is moved.

### Tried on the panel, 19 December 2026

Kubuntu 26.04, Linux 7.0.0-48, KWin 6.6.7, Radeon RX 7900 XTX, Corsair panel on DP-3, in a running
desktop session, with a throwaway test program and the EDID set at run time. The picture, the mouse
and the lock screen were checked by eye.

| Step | Result |
| :-- | :-- |
| The kernel marks the panel `non-desktop` | Works |
| KWin takes it out of the desktop and grants the lease | Works |
| The panel shows the picture, drawn once a second | Works after the cable was reconnected |
| The mouse stays off the panel | Works |
| The picture keeps updating while the screen is locked | Works |
| As an ordinary monitor, KWin switches it off and on again | Works |

**Do not reconnect the panel in software.** When DP-3 was switched off and on through
`/sys/class/drm/card1-DP-3/status` to load the EDID, DisplayPort link training failed at all five
switch-ons and the panel stayed dark. After a real cable reconnect it worked at the first attempt,
with the same EDID and the same mode-setting call. The exact fault in the driver is not known.

On 20 December the EDID was set from boot, with a boot entry used once. KWin offered the panel for lease
after login, and it showed the daemon's picture without a cable reconnect.

The same day the panel was leased at the SDDM login screen after a logout, and by the desktop session
after login. Each change took about 2 seconds. The owner also confirmed it at the login screen
after a restart, and with the screen locked.

On 20 December the real daemon and broker took the panel over from the test program in 0.2 seconds,
without a cable reconnect. After a restart of the daemon the panel was back in about 1 second, after a
restart of the broker in less than 0.1 seconds. At these changes the kernel sometimes logs
`REG_WAIT timeout ... dcn32_program_compbuf_size`; the display link reported no error.

### How the lease changes hands

1. The broker connects to the daemon's socket before it asks for the lease. Without a daemon it
   leaves the panel alone, because a leased panel that nobody draws on is dark.
2. It sends the lease's file descriptor with one byte, the version of the protocol, and closes its
   own copy.
3. The connection stays open. When either side closes it, or KWin ends the lease, both let go and the
   broker starts again.

The permissions of the socket say who may connect. Started by hand, the daemon lets in only its own user,
in a folder only that user can open. As a system service it runs with the group `pumpface`, and only its
members can open the folder: the desktop user and the greeter's. At the login screen the broker is a
service of the `sddm` user's own systemd manager, so SDDM's settings stay as they are. Only the daemon can
write to the folder. A user's services join a group when that user's systemd manager starts, so
`pumpface-setup` asks for a restart the first time.

Two notes for the installer:

- With Secure Boot, kernel lockdown blocks the `edid_override` file in debugfs.
  `drm.edid_firmware` works.
- If the lease does not work at the login screen, the broker and the daemon's output change. The
  layout format, the renderer and the designer do not.

## Decisions

| Decision | Easier | Harder |
| :-- | :-- | :-- |
| Rust for everything except the designer's user interface | Memory safety, fuzzing | Fewer ready-made KDE examples |
| Draw on the CPU | No GPU driver in the daemon; the same picture everywhere | Smooth animation; a full frame took 26 to 30 ms in one test |
| One renderer for the designer and the daemon | The preview is what the panel shows | Every widget must be drawn by our own code |
| Kirigami for the designer | Looks native in Plasma | Qt is C++, so this part is not only Rust |
| `cxx-qt` between Rust and Qt | The window is QML, everything behind it Rust | Building needs a C++ compiler and Qt's development files |
| The daemon reads sensors itself | Works before anyone logs in | KDE's sensor service, which belongs to a session, cannot be reused |
| Saving replaces the whole file | The daemon never reads half a layout; the version before is kept as `layout.yaml~` | Comments and formatting written by hand are lost |
| Layouts hold data only | A downloaded layout cannot run commands | No scripted widgets |

## Security

The daemon runs all the time and reads files others wrote, so it gets the least it needs:

- an unprivileged user, no access to home folders, and the network only on localhost for OpenLinkHub;
- layouts with limits on file size, number of widgets, text length and panel size;
- unknown fields refused, and picture names that can never be a path;
- pictures converted by the designer, so the daemon reads only PNG files, of a limited size. The whole
  picture is kept, so that it can be placed again later; the layout says which part is shown.

The designer reads pictures with decoders written in Rust, with limits on file size, sides and memory.
Both programs treat a crash in a picture library as a damaged picture.

`unsafe` code is forbidden in the workspace, with one exception: the designer's bridge to Qt, kept in
`view.rs`.

Rust does not prevent mistakes in permissions or logic. The socket between the broker and the daemon
hands over control of a display, so it needs the closest review.

## Testing

| What | How | State |
| :-- | :-- | :-- |
| Layout format | Unit tests, including refused input | Done |
| Renderer | Pixels that do not depend on installed fonts | Done |
| Widgets and themes | Reference images, with a font shipped for the tests | Planned |
| YAML, drawing, pictures (both the designer's import and the daemon's PNG files), broker messages, OpenLinkHub answers, sensor files, editing | `cargo-fuzz`, with `make fuzz` | Done; a short round runs in CI |
| Sensors | Made-up `/proc` and `/sys` files and a made-up OpenLinkHub | Done |
| Handover and daemon | Ordinary files in place of a lease, including refused ones | Done |
| Designer | Unit tests of the editing; the real window off screen, used with a mouse and a keyboard | Done |
| Broker | A made-up compositor, so that CI needs no panel | Planned |

## Next steps

1. The first release, in the LemcheNET apt repository.
2. Setting the EDID from the package, for computers other than the maintainer's.
