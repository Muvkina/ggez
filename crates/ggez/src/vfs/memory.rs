//! An in-memory, writable filesystem root: the save folder where there's no real one (in a
//! browser, or on a platform without a home folder). Its contents are lost when the game ends.

use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use super::{sanitize_path, OpenOptions, VFile, VMetadata, VFS};
use crate::{GameError, GameResult};

/// The bytes of one file, shared between the filesystem and every open handle to it, so a write
/// through a handle is visible to the next `open`.
type FileContents = Arc<Mutex<Vec<u8>>>;

#[derive(Debug, Clone)]
enum MemoryEntry {
    File(FileContents),
    Directory,
}

/// A writable filesystem kept in memory. Paths work like in `PhysicalFS`: absolute, with no
/// `..`, and a file's parent folder must exist (`mkdir` creates folders and their parents).
#[derive(Debug)]
pub(crate) struct MemoryFS {
    /// What `to_path_buf` reports, so `Filesystem` can recognize this root.
    name: PathBuf,
    /// Every file and folder by its path relative to the root (the root itself isn't stored).
    entries: Mutex<BTreeMap<PathBuf, MemoryEntry>>,
}

impl MemoryFS {
    pub(crate) fn new(name: impl Into<PathBuf>) -> Self {
        MemoryFS {
            name: name.into(),
            entries: Mutex::new(BTreeMap::new()),
        }
    }

    fn lock_entries(&self) -> MutexGuard<'_, BTreeMap<PathBuf, MemoryEntry>> {
        // A panic while holding the lock can't leave the map half-changed (every change is a
        // single insert or remove), so a poisoned lock is still usable.
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// `path` relative to the root, or an error for relative paths and `..`.
fn relative_path(path: &Path) -> GameResult<PathBuf> {
    sanitize_path(path).ok_or_else(|| {
        GameError::FilesystemError(format!(
            "Path {path:?} is not valid: must be an absolute path with no references to parent \
             directories"
        ))
    })
}

fn not_found(path: &Path) -> GameError {
    GameError::IOError(Arc::new(io::Error::new(
        io::ErrorKind::NotFound,
        format!("{} not found in the in-memory filesystem", path.display()),
    )))
}

/// Whether `path` is the root or an existing folder.
fn is_directory(entries: &BTreeMap<PathBuf, MemoryEntry>, path: &Path) -> bool {
    path.as_os_str().is_empty() || matches!(entries.get(path), Some(MemoryEntry::Directory))
}

impl VFS for MemoryFS {
    fn open_options(&self, path: &Path, open_options: OpenOptions) -> GameResult<Box<dyn VFile>> {
        let relative = relative_path(path)?;
        let mut entries = self.lock_entries();
        let contents = match entries.get(&relative) {
            Some(MemoryEntry::File(contents)) => contents.clone(),
            Some(MemoryEntry::Directory) => {
                return Err(GameError::FilesystemError(format!(
                    "{} is a folder, not a file",
                    path.display()
                )))
            }
            None if open_options.create => {
                let parent = relative.parent().unwrap_or(Path::new(""));
                if !is_directory(&entries, parent) {
                    return Err(not_found(path));
                }
                let contents = FileContents::default();
                let _ = entries.insert(relative, MemoryEntry::File(contents.clone()));
                contents
            }
            None => return Err(not_found(path)),
        };
        if open_options.truncate {
            lock_contents(&contents).clear();
        }
        Ok(Box::new(MemoryFile {
            contents,
            position: 0,
            options: open_options,
        }))
    }

    fn mkdir(&self, path: &Path) -> GameResult {
        let relative = relative_path(path)?;
        let mut entries = self.lock_entries();
        // Like `create_dir_all`: every missing folder on the way is created.
        for folder in relative
            .ancestors()
            .filter(|folder| !folder.as_os_str().is_empty())
        {
            match entries.get(folder) {
                Some(MemoryEntry::File(_)) => {
                    return Err(GameError::FilesystemError(format!(
                        "{} is a file, so it can't contain a folder",
                        folder.display()
                    )))
                }
                Some(MemoryEntry::Directory) => {}
                None => {
                    let _ = entries.insert(folder.to_path_buf(), MemoryEntry::Directory);
                }
            }
        }
        Ok(())
    }

    fn rm(&self, path: &Path) -> GameResult {
        let relative = relative_path(path)?;
        let mut entries = self.lock_entries();
        let has_children = entries
            .keys()
            .any(|entry_path| entry_path.parent() == Some(relative.as_path()));
        if has_children {
            return Err(GameError::FilesystemError(format!(
                "{} is a folder that isn't empty",
                path.display()
            )));
        }
        entries
            .remove(&relative)
            .map(|_| ())
            .ok_or_else(|| not_found(path))
    }

    fn rmrf(&self, path: &Path) -> GameResult {
        let relative = relative_path(path)?;
        let mut entries = self.lock_entries();
        if !entries.contains_key(&relative) {
            return Err(not_found(path));
        }
        entries.retain(|entry_path, _| !entry_path.starts_with(&relative));
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        relative_path(path).is_ok_and(|relative| {
            let entries = self.lock_entries();
            is_directory(&entries, &relative) || entries.contains_key(&relative)
        })
    }

    fn metadata(&self, path: &Path) -> GameResult<Box<dyn VMetadata>> {
        let relative = relative_path(path)?;
        let entries = self.lock_entries();
        let metadata = if is_directory(&entries, &relative) {
            MemoryMetadata {
                is_dir: true,
                len: 0,
            }
        } else if let Some(MemoryEntry::File(contents)) = entries.get(&relative) {
            MemoryMetadata {
                is_dir: false,
                len: lock_contents(contents).len() as u64,
            }
        } else {
            return Err(not_found(path));
        };
        Ok(Box::new(metadata))
    }

    fn read_dir(&self, path: &Path, dst: &mut Vec<PathBuf>) -> GameResult<()> {
        let relative = relative_path(path)?;
        let entries = self.lock_entries();
        if !is_directory(&entries, &relative) {
            return Err(not_found(path));
        }
        // Children are listed as `path` joined with their name, like `PhysicalFS` does.
        for entry_path in entries.keys() {
            if entry_path.parent() == Some(relative.as_path()) {
                if let Some(file_name) = entry_path.file_name() {
                    dst.push(path.join(file_name));
                }
            }
        }
        Ok(())
    }

    fn to_path_buf(&self) -> Option<PathBuf> {
        Some(self.name.clone())
    }
}

fn lock_contents(contents: &FileContents) -> MutexGuard<'_, Vec<u8>> {
    // As in `lock_entries`: no operation leaves the bytes half-changed.
    contents
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct MemoryMetadata {
    is_dir: bool,
    len: u64,
}

impl VMetadata for MemoryMetadata {
    fn is_dir(&self) -> bool {
        self.is_dir
    }

    fn is_file(&self) -> bool {
        !self.is_dir
    }

    fn len(&self) -> u64 {
        self.len
    }
}

/// An open file in a `MemoryFS`.
#[derive(Debug)]
struct MemoryFile {
    contents: FileContents,
    position: u64,
    options: OpenOptions,
}

impl Read for MemoryFile {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if !self.options.read {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "file not opened for reading",
            ));
        }
        let contents = lock_contents(&self.contents);
        let start = (self.position as usize).min(contents.len());
        let count = buffer.len().min(contents.len() - start);
        buffer[..count].copy_from_slice(&contents[start..start + count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Write for MemoryFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if !(self.options.write || self.options.append) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "file not opened for writing",
            ));
        }
        let mut contents = lock_contents(&self.contents);
        if self.options.append {
            self.position = contents.len() as u64;
        }
        let start = self.position as usize;
        let end = start + bytes.len();
        // Writing past the end fills the gap with zeros, like a real file.
        if contents.len() < end {
            contents.resize(end, 0);
        }
        contents[start..end].copy_from_slice(bytes);
        self.position = end as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for MemoryFile {
    fn seek(&mut self, seek_from: SeekFrom) -> io::Result<u64> {
        let length = lock_contents(&self.contents).len() as i64;
        let new_position = match seek_from {
            SeekFrom::Start(offset) => offset as i64,
            SeekFrom::End(offset) => length + offset,
            SeekFrom::Current(offset) => self.position as i64 + offset,
        };
        if new_position < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek before the start of the file",
            ));
        }
        self.position = new_position as u64;
        Ok(self.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_to_string(filesystem: &MemoryFS, path: &str) -> String {
        let mut text = String::new();
        let _ = filesystem
            .open(Path::new(path))
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    #[test]
    fn written_files_can_be_read_back_and_appended_to() {
        let filesystem = MemoryFS::new("memory");
        filesystem
            .create(Path::new("/save.txt"))
            .unwrap()
            .write_all(b"level 1")
            .unwrap();
        assert_eq!(read_to_string(&filesystem, "/save.txt"), "level 1");
        filesystem
            .append(Path::new("/save.txt"))
            .unwrap()
            .write_all(b", level 2")
            .unwrap();
        assert_eq!(read_to_string(&filesystem, "/save.txt"), "level 1, level 2");
        // `create` truncates an existing file.
        filesystem
            .create(Path::new("/save.txt"))
            .unwrap()
            .write_all(b"new")
            .unwrap();
        assert_eq!(read_to_string(&filesystem, "/save.txt"), "new");
    }

    #[test]
    fn folders_list_their_direct_children() {
        let filesystem = MemoryFS::new("memory");
        filesystem.mkdir(Path::new("/saves/slots")).unwrap();
        let _ = filesystem.create(Path::new("/saves/a.json")).unwrap();
        let _ = filesystem.create(Path::new("/saves/slots/1.json")).unwrap();
        let mut children = Vec::new();
        filesystem
            .read_dir(Path::new("/saves"), &mut children)
            .unwrap();
        assert_eq!(
            children,
            [
                PathBuf::from("/saves/a.json"),
                PathBuf::from("/saves/slots")
            ]
        );
        assert!(filesystem.metadata(Path::new("/saves")).unwrap().is_dir());
        assert!(filesystem.exists(Path::new("/")));
    }

    #[test]
    fn missing_parents_and_non_empty_folders_are_errors() {
        let filesystem = MemoryFS::new("memory");
        assert!(filesystem.create(Path::new("/missing/file.txt")).is_err());
        filesystem.mkdir(Path::new("/saves")).unwrap();
        let _ = filesystem.create(Path::new("/saves/a.json")).unwrap();
        assert!(filesystem.rm(Path::new("/saves")).is_err());
        filesystem.rmrf(Path::new("/saves")).unwrap();
        assert!(!filesystem.exists(Path::new("/saves/a.json")));
        assert!(filesystem.open(Path::new("/../escape")).is_err());
    }
}
