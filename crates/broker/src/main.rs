//! `pumpface-broker`: leases the panel from the compositor and hands it to `pumpfaced`.
//!
//! It runs in the greeter and in the desktop session. The compositor ends the lease when this
//! program stops, so it keeps running for as long as the panel is in use.

use pumpface_panel::handover::{self, Received};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    env,
    error::Error,
    io::ErrorKind,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    path::PathBuf,
    process::ExitCode,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry::{self, WlRegistry},
};
use wayland_protocols::wp::drm_lease::v1::client::{
    wp_drm_lease_connector_v1::{self as connector, WpDrmLeaseConnectorV1},
    wp_drm_lease_device_v1::{self as device, WpDrmLeaseDeviceV1},
    wp_drm_lease_request_v1::{self as request, WpDrmLeaseRequestV1},
    wp_drm_lease_v1::{self as lease, WpDrmLeaseV1},
};

const USAGE: &str = "\
usage: pumpface-broker [--output <name>] [--socket <path>] [--list]

  --output  the output to lease, such as DP-3
            (default: the first one that describes itself as an iCUE LINK screen)
  --socket  where pumpfaced listens
            (default: /run/pumpface/handover.sock, or else
            $XDG_RUNTIME_DIR/pumpface/handover.sock)
  --list    show the outputs the compositor offers for lease, then stop";

/// How the Corsair panels describe themselves. Virtual reality headsets are offered for lease as
/// well, so the broker must not take just any output.
const DESCRIPTION: &str = "iCUE LINK";
const NOT_A_MEMBER: &str =
    "this session is not in the group pumpface; after joining it, restart the computer";
const RETRY: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Options {
    output: Option<String>,
    socket: Option<PathBuf>,
    list: bool,
}

struct Offer {
    connector: WpDrmLeaseConnectorV1,
    name: String,
    description: String,
}

#[derive(Default)]
struct State {
    offers: Vec<Offer>,
    granted: Option<OwnedFd>,
    finished: bool,
}

fn main() -> ExitCode {
    match options().and_then(|o| run(&o)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pumpface-broker: {e}");
            ExitCode::FAILURE
        }
    }
}

fn options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options::default();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" => options.output = Some(args.next().ok_or(USAGE)?),
            "--socket" => options.socket = Some(args.next().ok_or(USAGE)?.into()),
            "--list" => options.list = true,
            _ => return Err(USAGE.into()),
        }
    }
    Ok(options)
}

fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let device: WpDrmLeaseDeviceV1 = globals
        .bind(&handle, 1..=1, ())
        .map_err(|e| format!("the compositor does not lease displays: {e}"))?;
    let mut state = State::default();
    // One round for the offers, one for what they are called.
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    if options.list {
        for offer in &state.offers {
            println!("{}\t{}", offer.name, offer.description);
        }
        return Ok(());
    }

    eprintln!("waiting for the panel and for pumpfaced");
    let mut held: Option<(WpDrmLeaseV1, UnixStream)> = None;
    let mut retry = Instant::now();
    let mut refused = false;
    loop {
        queue.dispatch_pending(&mut state)?;
        if let Some(fd) = state.granted.take()
            && let Some((_, daemon)) = &held
        {
            match handover::send(daemon, fd.as_fd()) {
                Ok(()) => eprintln!("handed the panel to pumpfaced"),
                Err(e) => {
                    eprintln!("cannot reach pumpfaced: {e}");
                    state.finished = true;
                }
            }
            // Our copy of the descriptor closes here; the daemon's keeps the lease alive.
        }
        if std::mem::take(&mut state.finished)
            && let Some((lease, _)) = held.take()
        {
            eprintln!("the lease has ended");
            lease.destroy();
            retry = Instant::now() + RETRY;
        }
        if held.is_none()
            && Instant::now() >= retry
            && let Some(offer) = state.offers.iter().find(|o| wanted(o, options.output.as_deref()))
        {
            // First the daemon, then the panel: a leased panel without a daemon stays dark.
            match handover::connect(options.socket.as_deref()) {
                Ok(daemon) => {
                    eprintln!("asking for {}", offer.name);
                    let request = device.create_lease_request(&handle, ());
                    request.request_connector(&offer.connector);
                    held = Some((request.submit(&handle, ()), daemon));
                }
                Err(e) => {
                    if e.kind() == ErrorKind::PermissionDenied && !refused {
                        refused = true;
                        eprintln!("not allowed to reach pumpfaced: {NOT_A_MEMBER}");
                    }
                    retry = Instant::now() + RETRY;
                }
            }
        }
        let daemon = held.as_ref().map(|(_, daemon)| daemon);
        if wait(&connection, &mut queue, daemon)? {
            state.finished = true;
        }
    }
}

fn wanted(offer: &Offer, output: Option<&str>) -> bool {
    match output {
        Some(name) => offer.name == name,
        None => offer.description.contains(DESCRIPTION),
    }
}

/// Waits for the compositor or the daemon, at most until the next try. Says whether the daemon
/// closed the connection.
fn wait(
    connection: &Connection,
    queue: &mut EventQueue<State>,
    daemon: Option<&UnixStream>,
) -> Result<bool, Box<dyn Error>> {
    connection.flush()?;
    let Some(guard) = queue.prepare_read() else { return Ok(false) };
    let wayland = guard.connection_fd();
    let mut fds = vec![PollFd::new(&wayland, PollFlags::IN)];
    fds.extend(daemon.map(|d| PollFd::new(d, PollFlags::IN)));
    let timeout = Timespec { tv_sec: RETRY.as_secs().cast_signed(), tv_nsec: 0 };
    match poll(&mut fds, Some(&timeout)) {
        Ok(_) | Err(rustix::io::Errno::INTR) => {}
        Err(e) => return Err(e.into()),
    }
    let ready: Vec<bool> = fds.iter().map(|fd| !fd.revents().is_empty()).collect();
    if ready[0] {
        guard.read()?;
    }
    Ok(match daemon {
        Some(daemon) if ready[1] => match handover::receive(daemon) {
            Ok(Received::Closed) => true,
            Err(e) => e.kind() != ErrorKind::WouldBlock,
            Ok(Received::Lease(_)) => true,
        },
        _ => false,
    })
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpDrmLeaseDeviceV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpDrmLeaseDeviceV1,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let device::Event::Connector { id } = event {
            let offer = Offer { connector: id, name: String::new(), description: String::new() };
            state.offers.push(offer);
        }
    }

    event_created_child!(State, WpDrmLeaseDeviceV1, [
        device::EVT_CONNECTOR_OPCODE => (WpDrmLeaseConnectorV1, ())
    ]);
}

impl Dispatch<WpDrmLeaseConnectorV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &WpDrmLeaseConnectorV1,
        event: connector::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let offer = state.offers.iter_mut().find(|o| o.connector == *proxy);
        match (event, offer) {
            (connector::Event::Name { name }, Some(offer)) => offer.name = name,
            (connector::Event::Description { description }, Some(offer)) => {
                offer.description = description;
            }
            (connector::Event::Withdrawn, _) => {
                state.offers.retain(|o| o.connector != *proxy);
                proxy.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<WpDrmLeaseRequestV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &WpDrmLeaseRequestV1,
        _: request::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpDrmLeaseV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpDrmLeaseV1,
        event: lease::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            lease::Event::LeaseFd { leased_fd } => state.granted = Some(leased_fd),
            lease::Event::Finished => state.finished = true,
            _ => {}
        }
    }
}
