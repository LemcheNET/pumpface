//! A layout file that is open in the designer: what is drawn, what is changed, and what is on disk.

use crate::{cut::Cut, editor::Editor, picture};
use jiff::ZonedDateTime;
use pumpface_core::BackgroundImage;
use pumpface_screen::{Pixmap, Screen};
use pumpface_sensors::Sensors;
use std::{
    error::Error,
    net::SocketAddr,
    path::{Path, PathBuf},
};

/// One picture of the panel: pixels of four bytes each (red, green, blue, opacity; premultiplied).
pub struct Frame {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// The layout with live readings, drawn with the same code as on the panel.
pub struct Document {
    file: PathBuf,
    open: Option<(Screen, Editor)>,
    sensors: Sensors,
    error: Option<String>,
    conflict: bool,
}

impl Document {
    pub fn new(file: PathBuf, hub: SocketAddr) -> Self {
        Self { file, open: None, sensors: Sensors::new(hub), error: None, conflict: false }
    }

    pub fn editor(&self) -> Option<&Editor> {
        self.open.as_ref().map(|(_, editor)| editor)
    }

    pub fn editor_mut(&mut self) -> Option<&mut Editor> {
        self.open.as_mut().map(|(_, editor)| editor)
    }

    /// What is wrong, if anything. The last good layout stays on the canvas.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Whether another program changed the file while there were changes here that are not saved.
    pub fn conflict(&self) -> bool {
        self.conflict
    }

    /// Once a second: takes new readings, and loads the file again if it changed.
    pub fn refresh(&mut self) -> Option<Frame> {
        match &mut self.open {
            None => self.load(),
            Some((screen, editor)) if editor.is_changed() => {
                self.conflict = screen.changed_on_disk();
            }
            Some((screen, editor)) => {
                self.conflict = false;
                match screen.reload() {
                    Ok(true) => {
                        *editor = Editor::new(screen.layout().clone());
                        self.error = None;
                    }
                    Ok(false) => {}
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
        }
        let values = self.sensors.read();
        if let Some((screen, _)) = &mut self.open {
            screen.add_readings(values);
        }
        self.draw()
    }

    /// Draws the layout as it is now, with the readings it has.
    pub fn draw(&mut self) -> Option<Frame> {
        let (screen, editor) = self.open.as_mut()?;
        let picture =
            screen.set_layout(editor.layout()).and_then(|()| screen.draw(&ZonedDateTime::now()));
        match picture {
            Ok(picture) => {
                let (width, height) = (picture.width(), picture.height());
                Some(Frame { pixels: picture.take(), width, height })
            }
            Err(e) => {
                self.error = Some(e.to_string());
                None
            }
        }
    }

    /// Tries a picture from anywhere as the background. Its darkness stays as it was.
    pub fn try_picture(&mut self, file: &Path) -> Result<(), Box<dyn Error>> {
        let Some((screen, editor)) = &mut self.open else { return Ok(()) };
        let picture = picture::read(file)?;
        screen.add_picture(picture.name.clone(), picture.pixels);
        let dim = editor.layout().background.image.as_ref().map_or(0.0, |image| image.dim);
        let fit = pumpface_core::Fit::Fill;
        editor.try_background(Some(BackgroundImage { file: picture.name, fit, dim }));
        Ok(())
    }

    /// The background picture that was drawn last, and how it is cut.
    #[allow(clippy::cast_precision_loss)] // a side is at most 8192
    pub fn background(&self) -> Option<(&BackgroundImage, &Pixmap, Cut)> {
        let (screen, _) = self.open.as_ref()?;
        let (image, picture) = (screen.layout().background.image.as_ref()?, screen.picture()?);
        let panel = screen.size();
        let cut = Cut {
            picture: (picture.width() as f32, picture.height() as f32),
            panel: (panel.0 as f32, panel.1 as f32),
        };
        Some((image, picture, cut))
    }

    /// Saves the changes. The daemon then shows them on the panel. Says whether it worked.
    pub fn save(&mut self) -> bool {
        let Some((screen, editor)) = &mut self.open else { return false };
        editor.release();
        let mut save = || -> Result<(), Box<dyn Error>> {
            screen.set_layout(editor.layout())?;
            screen.save()
        };
        match save() {
            Ok(()) => {
                editor.mark_saved();
                (self.error, self.conflict) = (None, false);
                true
            }
            Err(e) => {
                self.error = Some(format!("not saved: {e}"));
                false
            }
        }
    }

    /// Drops the changes and loads the file again. If it cannot be read, the changes stay.
    pub fn discard(&mut self) {
        self.load();
    }

    fn load(&mut self) {
        match Screen::new(self.file.clone()) {
            Ok(screen) => {
                let editor = Editor::new(screen.layout().clone());
                self.open = Some((screen, editor));
                (self.error, self.conflict) = (None, false);
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::SystemTime};

    const GOOD: &str = "version: 1\nname: First\npanel: {width: 90, height: 160}\nwidgets: []\n";

    /// Saves with a time of its own: two saves in a row can otherwise get the same one.
    fn save(file: &PathBuf, text: &str, seconds: u64) {
        fs::write(file, text).unwrap();
        let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
        fs::File::options().write(true).open(file).unwrap().set_modified(time).unwrap();
    }

    fn name(document: &Document) -> &str {
        document.editor().map_or("", |e| &e.layout().name)
    }

    #[test]
    fn follows_the_file_and_keeps_the_last_good_layout() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("layout.yaml");
        // Nothing listens on this port, so no real readings are used.
        let mut document = Document::new(file.clone(), "127.0.0.1:1".parse().unwrap());
        assert!(document.refresh().is_none());
        assert!(document.error().is_some(), "the file is missing");

        save(&file, GOOD, 1);
        let frame = document.refresh().unwrap();
        assert_eq!((frame.width, frame.height, frame.pixels.len()), (90, 160, 90 * 160 * 4));
        assert_eq!((name(&document), document.error()), ("First", None));

        save(&file, "nonsense: [", 2);
        for _ in 0..2 {
            assert!(document.refresh().is_some());
            assert_eq!(name(&document), "First");
            assert!(document.error().is_some(), "the mistake must stay in view");
        }

        save(&file, &GOOD.replace("First", "Second"), 3);
        assert!(document.refresh().is_some());
        assert_eq!((name(&document), document.error()), ("Second", None));
    }

    #[test]
    fn saves_only_when_asked_and_notices_other_programs() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("layout.yaml");
        save(&file, GOOD, 1);
        let mut document = Document::new(file.clone(), "127.0.0.1:1".parse().unwrap());
        document.refresh();
        assert!(document.editor_mut().unwrap().add("clock"));
        document.refresh();
        assert_eq!(fs::read_to_string(&file).unwrap(), GOOD);
        assert!(!document.conflict());

        // Another program saves: our change stays, and saving keeps the other version as a copy.
        let other = GOOD.replace("First", "Other");
        save(&file, &other, 2);
        document.refresh();
        assert!(document.conflict() && document.editor().unwrap().is_changed());
        assert!(document.save());
        document.refresh();
        assert!(!document.conflict() && !document.editor().unwrap().is_changed());
        assert!(document.editor().unwrap().can_undo(), "saving does not end the undo");
        assert!(fs::read_to_string(&file).unwrap().contains("clock"));
        assert_eq!(fs::read_to_string(folder.path().join("layout.yaml~")).unwrap(), other);

        document.editor_mut().unwrap().add("date");
        document.discard();
        assert_eq!(document.editor().unwrap().layout().widgets.len(), 1);
    }

    #[test]
    fn keeps_the_changes_when_saving_fails() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("gone").join("layout.yaml");
        fs::create_dir(file.parent().unwrap()).unwrap();
        save(&file, GOOD, 1);
        let mut document = Document::new(file.clone(), "127.0.0.1:1".parse().unwrap());
        document.refresh();
        document.editor_mut().unwrap().add("clock");
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
        assert!(!document.save());
        assert!(document.error().unwrap().contains("not saved"));
        assert!(document.editor().unwrap().is_changed());
    }
}
