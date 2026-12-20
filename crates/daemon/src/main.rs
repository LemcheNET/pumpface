//! `pumpfaced`: draws the active layout on the panel, once a second.
//!
//! It never opens a display itself. `pumpface-broker` sends it a lease, and it draws until the
//! lease ends, then waits for the next one.

use jiff::{Timestamp, ZonedDateTime};
use pumpface_panel::{
    Panel,
    handover::{self, Access, Listener, Received},
};
use pumpface_screen::Screen;
use pumpface_sensors::{HUB_ADDRESS, Sensors};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    env, error::Error, io::ErrorKind, os::unix::net::UnixStream, path::PathBuf, process::ExitCode,
    thread, time::Duration,
};

const USAGE: &str = "\
usage: pumpfaced --layout <file.yaml> [--socket <path>] [--group]
                 [--hub <address>] [--picture <file.png>]

  --layout   the layout to show; it is loaded again when the file changes
  --socket   where to wait for pumpface-broker
             (default: $XDG_RUNTIME_DIR/pumpface/handover.sock)
  --group    let every member of the group that pumpfaced runs as hand over the panel
             (default: only the user who runs pumpfaced)
  --hub      where OpenLinkHub listens, on this computer only (default: 127.0.0.1:27003)
  --picture  save one picture with the current readings, then stop";

/// Connections that have not sent a lease yet. There is never a reason for more than a few.
const MAX_WAITING: usize = 4;

#[derive(Default)]
struct Options {
    layout: Option<PathBuf>,
    socket: Option<PathBuf>,
    group: bool,
    hub: Option<PathBuf>,
    picture: Option<PathBuf>,
}

fn main() -> ExitCode {
    match options().and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pumpfaced: {e}");
            ExitCode::FAILURE
        }
    }
}

fn options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let slot = match arg.to_str() {
            Some("--layout") => &mut options.layout,
            Some("--socket") => &mut options.socket,
            Some("--hub") => &mut options.hub,
            Some("--group") => {
                options.group = true;
                continue;
            }
            Some("--picture") => &mut options.picture,
            _ => return Err(USAGE.into()),
        };
        *slot = Some(args.next().ok_or(USAGE)?.into());
    }
    Ok(options)
}

fn run(options: Options) -> Result<(), Box<dyn Error>> {
    let mut screen = Screen::new(options.layout.ok_or(USAGE)?)?;
    let hub = match options.hub {
        Some(hub) => hub.to_str().ok_or(USAGE)?.parse().map_err(|_| USAGE)?,
        None => HUB_ADDRESS,
    };
    if !hub.ip().is_loopback() {
        return Err("OpenLinkHub must be on this computer".into());
    }
    let mut sensors = Sensors::new(hub);
    if let Some(file) = options.picture {
        // The load needs two readings, and OpenLinkHub a moment to answer.
        sensors.read();
        thread::sleep(Duration::from_secs(1));
        screen.add_readings(sensors.read());
        screen.draw(&ZonedDateTime::now())?.save_png(file)?;
        return Ok(());
    }
    let socket = options.socket.map_or_else(handover::user_socket, Ok)?;
    let access = if options.group { Access::Group } else { Access::Owner };
    let listener = Listener::bind(&socket, access)?;
    eprintln!("waiting for the panel on {}", socket.display());
    serve(&listener, &mut screen, &mut sensors)
}

fn serve(
    listener: &Listener,
    screen: &mut Screen,
    sensors: &mut Sensors,
) -> Result<(), Box<dyn Error>> {
    let mut waiting: Vec<UnixStream> = Vec::new();
    let mut active: Option<(UnixStream, Panel)> = None;
    let mut drawn = Timestamp::now().as_second() - 1;
    loop {
        let now = ZonedDateTime::now();
        if now.timestamp().as_second() != drawn {
            drawn = now.timestamp().as_second();
            match screen.reload() {
                Ok(true) => eprintln!("loaded the changed layout"),
                Ok(false) => {}
                Err(e) => eprintln!("kept the old layout: {e}"),
            }
            // Read without a panel too, so that the graphs are full when one arrives.
            screen.add_readings(sensors.read());
            let frame = screen.draw(&now)?;
            if let Some((_, panel)) = &mut active
                && let Err(e) = panel.show(frame.data())
            {
                eprintln!("lost the panel: {e}");
                active = None;
            }
        }

        // Until the clock changes.
        let wait = 1_000_000_000 - i64::from(Timestamp::now().subsec_nanosecond());
        let (listening, pending, current) = wait_for(listener, &waiting, active.as_ref(), wait)?;
        if current && let Some((stream, _)) = &active {
            // The broker sends nothing more, so this is the end of the lease.
            if !matches!(handover::receive(stream), Err(e) if e.kind() == ErrorKind::WouldBlock) {
                eprintln!("the broker took the panel back");
                active = None;
            }
        }
        for at in pending.into_iter().rev() {
            let stream = waiting.swap_remove(at);
            match handover::receive(&stream) {
                Ok(Received::Lease(lease)) => {
                    let (width, height) = screen.size();
                    match Panel::new(lease, width, height) {
                        Ok(panel) => {
                            eprintln!("drawing on the panel, {width}x{height}");
                            active = Some((stream, panel));
                            drawn -= 1; // Draw at once.
                        }
                        Err(e) => eprintln!("cannot use the lease: {e}"),
                    }
                }
                Ok(Received::Closed) => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => waiting.push(stream),
                Err(e) => eprintln!("refused a handover: {e}"),
            }
        }
        if listening {
            match listener.accept() {
                Ok(stream) if waiting.len() < MAX_WAITING => waiting.push(stream),
                Ok(_) => eprintln!("refused a connection: too many are waiting"),
                Err(e) => eprintln!("{e}"),
            }
        }
    }
}

/// Waits for a connection or a message. Says whether someone connects, which of the waiting
/// connections have something to read, and whether the active one has.
fn wait_for(
    listener: &Listener,
    waiting: &[UnixStream],
    active: Option<&(UnixStream, Panel)>,
    nanoseconds: i64,
) -> Result<(bool, Vec<usize>, bool), Box<dyn Error>> {
    let mut fds = vec![PollFd::new(listener, PollFlags::IN)];
    fds.extend(waiting.iter().map(|s| PollFd::new(s, PollFlags::IN)));
    fds.extend(active.map(|(s, _)| PollFd::new(s, PollFlags::IN)));
    let timeout =
        Timespec { tv_sec: nanoseconds / 1_000_000_000, tv_nsec: nanoseconds % 1_000_000_000 };
    match poll(&mut fds, Some(&timeout)) {
        Ok(_) | Err(rustix::io::Errno::INTR) => {}
        Err(e) => return Err(e.into()),
    }
    let ready: Vec<bool> = fds.iter().map(|fd| !fd.revents().is_empty()).collect();
    let pending = (0..waiting.len()).filter(|i| ready[i + 1]).collect();
    Ok((ready[0], pending, ready.get(waiting.len() + 1).copied().unwrap_or(false)))
}
