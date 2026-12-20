use drm::{
    Device,
    buffer::{Buffer, DrmFourcc},
    control::{
        Device as ControlDevice, Mode, connector, crtc, dumbbuffer::DumbBuffer, framebuffer,
    },
};
use std::{
    fmt, io,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
};

/// Why the panel cannot be used.
#[derive(Debug)]
pub enum PanelError {
    /// The lease is not for exactly one display.
    NotOneDisplay,
    /// The display cannot show a picture of this size.
    NoMode(u32, u32),
    /// The picture is not of the size the panel was set up for.
    WrongSize,
    /// The kernel refused, for example because the lease has ended.
    Kernel(io::Error),
}

impl fmt::Display for PanelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOneDisplay => f.write_str("the lease is not for exactly one display"),
            Self::NoMode(w, h) => write!(f, "the display has no {w}x{h} mode"),
            Self::WrongSize => f.write_str("the picture does not have the size of the panel"),
            Self::Kernel(e) => write!(f, "the kernel refused: {e}"),
        }
    }
}

impl std::error::Error for PanelError {}

impl From<io::Error> for PanelError {
    fn from(error: io::Error) -> Self {
        Self::Kernel(error)
    }
}

struct Card(OwnedFd);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl Device for Card {}
impl ControlDevice for Card {}

/// A leased display. Dropping it closes the lease.
pub struct Panel {
    card: Card,
    connector: connector::Handle,
    crtc: crtc::Handle,
    mode: Mode,
    buffers: [(DumbBuffer, framebuffer::Handle); 2],
    next: usize,
    width: u32,
    height: u32,
}

impl Panel {
    /// Sets up the display behind a lease. The panel switches on with the first picture.
    pub fn new(lease: OwnedFd, width: u32, height: u32) -> Result<Self, PanelError> {
        let card = Card(lease);
        let resources = card.resource_handles()?;
        let ([connector], [crtc]) = (resources.connectors(), resources.crtcs()) else {
            return Err(PanelError::NotOneDisplay);
        };
        let info = card.get_connector(*connector, false)?;
        let size = (u16::try_from(width), u16::try_from(height));
        let mode = info
            .modes()
            .iter()
            .find(|m| (Ok(m.size().0), Ok(m.size().1)) == size)
            .copied()
            .ok_or(PanelError::NoMode(width, height))?;
        let buffer = || -> io::Result<_> {
            let buffer = card.create_dumb_buffer((width, height), DrmFourcc::Xrgb8888, 32)?;
            let framebuffer = card.add_framebuffer(&buffer, 24, 32)?;
            Ok((buffer, framebuffer))
        };
        let buffers = [buffer()?, buffer()?];
        Ok(Self { connector: *connector, crtc: *crtc, mode, buffers, next: 0, width, height, card })
    }

    /// Shows a picture: rows of red, green, blue and an ignored fourth byte.
    pub fn show(&mut self, picture: &[u8]) -> Result<(), PanelError> {
        let row = self.width as usize * 4;
        if picture.len() != row * self.height as usize {
            return Err(PanelError::WrongSize);
        }
        // Drawn out of sight, then shown in one step.
        let (buffer, framebuffer) = &mut self.buffers[self.next];
        let pitch = buffer.pitch() as usize;
        {
            let mut map = self.card.map_dumb_buffer(buffer)?;
            let rows = map.as_mut().chunks_exact_mut(pitch).zip(picture.chunks_exact(row));
            for (to, from) in rows {
                for (to, from) in to.as_chunks_mut::<4>().0.iter_mut().zip(from.as_chunks::<4>().0)
                {
                    *to = [from[2], from[1], from[0], 255];
                }
            }
        }
        let connectors = [self.connector];
        self.card.set_crtc(self.crtc, Some(*framebuffer), (0, 0), &connectors, Some(self.mode))?;
        self.next ^= 1;
        Ok(())
    }
}
