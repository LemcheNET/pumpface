//! A layout file, ready to draw: loads it and its picture, follows changes to the file, and keeps the
//! past readings for the graphs. The daemon and the designer both use it.

use jiff::ZonedDateTime;
use pumpface_core::{DateTime, Layout, MAX_YAML_BYTES, Snapshot};
pub use pumpface_render::Pixmap;
use pumpface_render::{MAX_GRAPH_POINTS, Renderer};
use std::{
    collections::BTreeMap,
    error::Error,
    fs::{self, File},
    io::{self, Read},
    panic::catch_unwind,
    path::{Path, PathBuf},
    time::SystemTime,
};

const MAX_PICTURE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PICTURE_SIDE: u32 = 8192;

/// The active layout and everything needed to draw it.
pub struct Screen {
    file: PathBuf,
    changed: Option<SystemTime>,
    layout: Layout,
    picture: Option<Pixmap>,
    /// Pictures that get a file only when a layout that uses them is saved.
    added: BTreeMap<String, Pixmap>,
    renderer: Renderer,
    values: BTreeMap<String, f64>,
    history: BTreeMap<String, Vec<f64>>,
}

impl Screen {
    /// Loads a layout.
    pub fn new(file: PathBuf) -> Result<Self, Box<dyn Error>> {
        let changed = modified(&file);
        let (layout, picture) = load(&file)?;
        let renderer = Renderer::new();
        let (values, history) = (BTreeMap::new(), BTreeMap::new());
        Ok(Self {
            file,
            changed,
            layout,
            picture,
            added: BTreeMap::new(),
            renderer,
            values,
            history,
        })
    }

    /// The layout that is drawn now.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The size of the picture.
    pub fn size(&self) -> (u32, u32) {
        (self.layout.panel.width, self.layout.panel.height)
    }

    /// Loads the layout again if its file changed. A layout with a mistake in it is an error, and
    /// the old one stays in use.
    pub fn reload(&mut self) -> Result<bool, Box<dyn Error>> {
        let changed = modified(&self.file);
        // An editor may remove the file for a moment while it saves.
        if changed.is_none() || changed == self.changed {
            return Ok(false);
        }
        self.changed = changed;
        (self.layout, self.picture) = load(&self.file)?;
        Ok(true)
    }

    /// Whether the file is another than the one loaded or saved last.
    pub fn changed_on_disk(&self) -> bool {
        let changed = modified(&self.file);
        changed.is_some() && changed != self.changed
    }

    /// The background picture of the layout that is drawn now.
    pub fn picture(&self) -> Option<&Pixmap> {
        self.picture.as_ref()
    }

    /// Lets layouts use a picture that has no file yet.
    pub fn add_picture(&mut self, name: String, picture: Pixmap) {
        self.added.insert(name, picture);
    }

    /// Draws another layout from now on, without saving it.
    pub fn set_layout(&mut self, layout: &Layout) -> Result<(), Box<dyn Error>> {
        if *layout == self.layout {
            return Ok(());
        }
        layout.validate()?;
        let name = |l: &Layout| l.background.image.as_ref().map(|i| i.file.clone());
        if name(layout) != name(&self.layout) {
            let added = name(layout).and_then(|name| self.added.get(&name).cloned());
            self.picture = match added {
                Some(picture) => Some(picture),
                None => load_picture(&self.file, layout)?,
            };
        }
        self.layout = layout.clone();
        Ok(())
    }

    /// Saves the layout that is drawn now. The daemon sees either the old file or the new one, never
    /// half of it. The version before is kept, with `~` after its name.
    pub fn save(&mut self) -> Result<(), Box<dyn Error>> {
        let yaml = self.layout.to_yaml()?;
        // A link stays a link: what it points to is replaced.
        let file = fs::canonicalize(&self.file).unwrap_or_else(|_| self.file.clone());
        let name = file.file_name().ok_or("the layout has no file name")?.to_string_lossy();
        let permissions = fs::metadata(&file).ok().map(|found| found.permissions());
        // The picture first: the daemon looks for it as soon as it sees the layout.
        if let Some(image) = &self.layout.background.image
            && let Some(picture) = self.added.get(&image.file)
        {
            let path = picture_path(&self.file, &image.file);
            if !path.exists() {
                replace(&path, &picture.encode_png()?, permissions.clone())?;
            }
        }
        if permissions.is_some() {
            fs::copy(&file, file.with_file_name(format!("{name}~")))?;
        }
        self.changed = replace(&file, yaml.as_bytes(), permissions)?;
        Ok(())
    }

    /// Remembers readings, for the numbers and the graphs.
    pub fn add_readings(&mut self, values: BTreeMap<String, f64>) {
        for (name, value) in &values {
            let past = self.history.entry(name.clone()).or_default();
            if past.len() >= MAX_GRAPH_POINTS {
                past.remove(0);
            }
            past.push(*value);
        }
        self.values = values;
    }

    /// Draws the layout with the latest readings.
    pub fn draw(&mut self, now: &ZonedDateTime) -> Result<Pixmap, Box<dyn Error>> {
        let time = DateTime {
            year: u16::try_from(now.year())?,
            month: u8::try_from(now.month())?,
            day: u8::try_from(now.day())?,
            hour: u8::try_from(now.hour())?,
            minute: u8::try_from(now.minute())?,
            second: u8::try_from(now.second())?,
        };
        let snapshot =
            Snapshot { time, values: self.values.clone(), history: self.history.clone() };
        Ok(self.renderer.render(&self.layout, &snapshot, self.picture.as_ref())?)
    }
}

fn modified(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).and_then(|m| m.modified()).ok()
}

fn load(file: &Path) -> Result<(Layout, Option<Pixmap>), Box<dyn Error>> {
    let yaml = String::from_utf8(read(file, MAX_YAML_BYTES as u64)?)?;
    let layout = Layout::from_yaml(&yaml)?;
    let picture = load_picture(file, &layout)?;
    Ok((layout, picture))
}

/// Refuses a PNG file that the `png` library (0.18.1) cannot take: a palette whose length is not a
/// whole number of colours makes it panic. Other kinds of files pass.
pub fn check_png(bytes: &[u8]) -> Result<(), &'static str> {
    const START: &[u8] = b"\x89PNG\r\n\x1a\n";
    let Some(mut rest) = bytes.strip_prefix(START) else { return Ok(()) };
    // Each chunk is a length, a name, the contents and a checksum.
    while let Some((head, after)) = rest.split_first_chunk::<8>() {
        let [a, b, c, d, name @ ..] = *head;
        let length = u32::from_be_bytes([a, b, c, d]);
        if &name == b"PLTE" && length % 3 != 0 {
            return Err("the PNG file has a damaged palette");
        }
        let next = usize::try_from(length).ok().and_then(|length| length.checked_add(4));
        let Some(next) = next.and_then(|next| after.get(next..)) else { break };
        rest = next;
    }
    Ok(())
}

/// Runs a picture library. If it panics, only this picture is lost, not the whole program.
pub fn guard<T>(decode: impl FnOnce() -> T + std::panic::UnwindSafe) -> Result<T, &'static str> {
    catch_unwind(decode).map_err(|_| "the picture is damaged")
}

/// Writes a whole file, so that nobody ever reads half of it. Returns when it was changed.
fn replace(
    file: &Path,
    bytes: &[u8],
    permissions: Option<fs::Permissions>,
) -> io::Result<Option<SystemTime>> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let new = file.with_file_name(format!(".{name}.new"));
    let write = || {
        fs::write(&new, bytes)?;
        if let Some(permissions) = permissions {
            fs::set_permissions(&new, permissions)?;
        }
        File::open(&new)?.sync_all()?;
        let changed = modified(&new);
        fs::rename(&new, file)?;
        Ok(changed)
    };
    let changed = write();
    if changed.is_err() {
        let _ = fs::remove_file(&new); // The first error is the one to report.
    }
    changed
}

/// Pictures are in the folder of the layout's file.
fn picture_path(file: &Path, name: &str) -> PathBuf {
    file.parent().unwrap_or(Path::new(".")).join(name)
}

/// Loads the background of a layout, from the folder of the layout's file.
fn load_picture(file: &Path, layout: &Layout) -> Result<Option<Pixmap>, Box<dyn Error>> {
    let Some(image) = &layout.background.image else { return Ok(None) };
    let path = picture_path(file, &image.file);
    Ok(Some(picture(&path).map_err(|e| format!("{}: {e}", path.display()))?))
}

fn read(file: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(file)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other(format!("larger than {limit} bytes")));
    }
    Ok(bytes)
}

/// Reads a PNG file, but first checks its size in pixels: a small file can unpack to gigabytes.
fn picture(file: &Path) -> Result<Pixmap, Box<dyn Error>> {
    let bytes = read(file, MAX_PICTURE_BYTES)?;
    let side = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    match (side(16), side(20)) {
        (Some(w), Some(h)) if w <= MAX_PICTURE_SIDE && h <= MAX_PICTURE_SIDE => {
            check_png(&bytes)?;
            Ok(guard(|| Pixmap::decode_png(&bytes))??)
        }
        _ => Err(format!("not a PNG of at most {MAX_PICTURE_SIDE} pixels a side").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    const FIRST: &str = "version: 1\nname: First\nwidgets: []\n";

    #[test]
    fn saves_whole_files_and_keeps_the_version_before() {
        let folder = tempfile::tempdir().unwrap();
        let (file, link) = (folder.path().join("layout.yaml"), folder.path().join("link.yaml"));
        fs::write(&file, FIRST).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        symlink("layout.yaml", &link).unwrap();

        let mut screen = Screen::new(link.clone()).unwrap();
        let second = Layout { name: "Second".into(), ..screen.layout().clone() };
        screen.set_layout(&second).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), FIRST, "nothing is saved yet");
        screen.save().unwrap();
        assert!(!screen.changed_on_disk(), "our own change is not news");
        assert!(!screen.reload().unwrap());

        let saved = Layout::from_yaml(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(saved, second);
        assert_eq!(fs::read_to_string(folder.path().join("layout.yaml~")).unwrap(), FIRST);
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o644);
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 3, "no leftovers");
    }

    #[test]
    fn refuses_to_draw_what_the_daemon_would_refuse() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("layout.yaml");
        fs::write(&file, FIRST).unwrap();
        let mut screen = Screen::new(file).unwrap();
        let bad = Layout { version: 2, ..screen.layout().clone() };
        assert!(screen.set_layout(&bad).is_err());
        assert_eq!(screen.layout().name, "First");
    }

    #[test]
    fn a_new_picture_gets_a_file_only_when_it_is_saved() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("layout.yaml");
        fs::write(&file, FIRST).unwrap();
        // The service runs as another user, so the picture must be as readable as the layout.
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        let mut screen = Screen::new(file.clone()).unwrap();
        for name in ["used.png", "unused.png"] {
            screen.add_picture(name.into(), Pixmap::new(3, 2).unwrap());
        }
        let yaml = format!("{FIRST}background: {{image: {{file: used.png}}}}\n");
        screen.set_layout(&Layout::from_yaml(&yaml).unwrap()).unwrap();
        assert_eq!(screen.picture().unwrap().width(), 3);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);

        screen.save().unwrap();
        let picture = folder.path().join("used.png");
        assert_eq!(fs::metadata(&picture).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 3, "layout, copy and picture");
        assert_eq!(Screen::new(file).unwrap().picture().unwrap().height(), 2);
    }

    #[test]
    fn a_damaged_palette_is_refused_and_not_a_crash() {
        let bad = include_bytes!("../tests/data/bad-palette.png");
        assert!(check_png(bad).is_err());
        assert!(guard(|| Pixmap::decode_png(bad)).is_err(), "needed until `png` is repaired");
        assert!(check_png(&Pixmap::new(2, 2).unwrap().encode_png().unwrap()).is_ok());
        for length in 0..bad.len() {
            let _ = check_png(&bad[..length]);
        }

        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("layout.yaml");
        fs::write(&file, FIRST).unwrap();
        fs::write(folder.path().join("bad.png"), bad).unwrap();
        let mut screen = Screen::new(file).unwrap();
        let yaml = format!("{FIRST}background: {{image: {{file: bad.png}}}}\n");
        assert!(screen.set_layout(&Layout::from_yaml(&yaml).unwrap()).is_err());
        assert!(screen.layout().background.image.is_none(), "the old layout stays");
    }
}
