use pumpface_sensors::HUB_ADDRESS;
use std::{ffi::OsString, net::SocketAddr, path::PathBuf, sync::OnceLock};

const USAGE: &str = "\
usage: pumpface-designer [<layout.yaml>] [--hub <address>] [--picture <file.png>]

  <layout.yaml>  the layout to open (default: the one on the panel)
  --hub          where OpenLinkHub listens, on this computer only (default: 127.0.0.1:27003)
  --picture      save a picture of the window, then stop";

/// The layout the installed daemon shows.
const ACTIVE_LAYOUT: &str = "/var/lib/pumpface-layout/layout.yaml";

static OPTIONS: OnceLock<Options> = OnceLock::new();

/// What the program was started with.
#[derive(Debug, PartialEq)]
pub struct Options {
    pub layout: PathBuf,
    pub hub: SocketAddr,
    pub picture: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self { layout: ACTIVE_LAYOUT.into(), hub: HUB_ADDRESS, picture: None }
    }
}

impl Options {
    pub fn read(args: impl Iterator<Item = OsString>) -> Result<Self, String> {
        let mut options = Self::default();
        let mut args = args;
        let mut layout = None;
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--hub") => {
                    let hub = args.next().ok_or(USAGE)?;
                    options.hub = hub.to_str().and_then(|h| h.parse().ok()).ok_or(USAGE)?;
                }
                Some("--picture") => options.picture = Some(args.next().ok_or(USAGE)?.into()),
                Some(text) if text.starts_with('-') => return Err(USAGE.into()),
                _ if layout.is_some() => return Err(USAGE.into()),
                _ => layout = Some(arg.into()),
            }
        }
        if !options.hub.ip().is_loopback() {
            return Err("OpenLinkHub must be on this computer".into());
        }
        options.layout = layout.unwrap_or(options.layout);
        Ok(options)
    }

    /// Keeps the options for the window: Qt creates its parts without any arguments.
    pub fn keep(self) -> Result<(), String> {
        OPTIONS.set(self).map_err(|_| "the options are already set".into())
    }

    pub fn get() -> &'static Self {
        OPTIONS.get_or_init(Self::default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[&str]) -> Result<Options, String> {
        Options::read(args.iter().map(OsString::from))
    }

    #[test]
    fn opens_the_active_layout_by_default() {
        assert_eq!(read(&[]).unwrap(), Options::default());
        assert_eq!(read(&["my.yaml"]).unwrap().layout, PathBuf::from("my.yaml"));
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        for args in [
            &["--nonsense"][..],
            &["one.yaml", "two.yaml"],
            &["--hub"],
            &["--hub", "nowhere"],
            &["--hub", "192.0.2.1:80"],
        ] {
            assert!(read(args).is_err(), "{args:?}");
        }
    }
}
