//! Files, on every platform the engine runs on.
//!
//! On desktop and phones this is `std::fs` itself (re-exported), plus
//! [`PathExt`], whose `fs_exists`, `fs_is_file` and `fs_is_dir` are
//! `Path::exists`, `is_file` and `is_dir`.
//!
//! In a web page (`wasm32-unknown-unknown`) `std::fs` has no files: every
//! call fails and `Path::exists` is always false. There this module is a
//! small in-memory file system with the same functions and types, so the
//! player can unpack a game it fetched and load it as from a folder. It
//! lives as long as the page, except the files under a folder the page
//! asks to keep ([`memory::keep`]): it is told of each change to them and
//! stores them in the browser (the web player keeps its data folder, where
//! saves and settings go).

#[cfg(not(target_arch = "wasm32"))]
pub use std::fs::*;

/// `Path::exists`, `is_file` and `is_dir` through this module's files, so
/// they also see a web page's in-memory ones.
pub trait PathExt {
    fn fs_exists(&self) -> bool;
    fn fs_is_file(&self) -> bool;
    fn fs_is_dir(&self) -> bool;
}

impl<P: AsRef<std::path::Path> + ?Sized> PathExt for P {
    fn fs_exists(&self) -> bool {
        metadata(self.as_ref()).is_ok()
    }

    fn fs_is_file(&self) -> bool {
        metadata(self.as_ref()).is_ok_and(|meta| meta.is_file())
    }

    fn fs_is_dir(&self) -> bool {
        metadata(self.as_ref()).is_ok_and(|meta| meta.is_dir())
    }
}

#[cfg(target_arch = "wasm32")]
pub use memory::*;

/// The in-memory file system a web page uses. It builds everywhere so its
/// tests run on desktop; only `wasm32` builds re-export it as this module.
pub mod memory {
    use std::collections::BTreeMap;
    use std::ffi::OsString;
    use std::io::{self, Read, Seek, SeekFrom, Write};
    use std::path::{Component, Path, PathBuf};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::SystemTime;

    #[derive(Clone)]
    enum Node {
        File(Arc<Vec<u8>>),
        Dir,
    }

    static NODES: Mutex<BTreeMap<PathBuf, Node>> = Mutex::new(BTreeMap::new());

    /// A change to a file in the folder given to [`keep`].
    #[derive(Debug, PartialEq, Eq)]
    pub enum Change<'a> {
        /// The file now holds these bytes.
        Wrote(&'a Path, &'a [u8]),
        Removed(&'a Path),
    }

    type Keeper = Box<dyn Fn(Change<'_>) + Send>;

    static KEEPER: Mutex<Option<(PathBuf, Keeper)>> = Mutex::new(None);

    /// Tells `keeper` of every file written in `folder` (and its folders)
    /// from now on, and of every one removed, so a host can store them
    /// outside the page and put them back next time with [`write`]. One
    /// folder at a time: a second call replaces the first.
    pub fn keep(folder: impl AsRef<Path>, keeper: impl Fn(Change<'_>) + Send + 'static) {
        *KEEPER
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) =
            Some((key(folder.as_ref()), Box::new(keeper)));
    }

    /// Tells the keeper of `changes` (a file's new bytes, or `None` once
    /// removed) in its folder. Called with the files' lock let go.
    fn tell(changes: &[(PathBuf, Option<Arc<Vec<u8>>>)]) {
        let keeper = KEEPER
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some((folder, keeper)) = keeper.as_ref() else {
            return;
        };
        for (path, bytes) in changes {
            if !path.starts_with(folder) {
                continue;
            }
            keeper(match bytes {
                Some(bytes) => Change::Wrote(path, bytes),
                None => Change::Removed(path),
            });
        }
    }

    /// The files at or under `path`.
    fn files_under(nodes: &BTreeMap<PathBuf, Node>, path: &Path) -> Vec<PathBuf> {
        nodes
            .iter()
            .filter(|(at, node)| at.starts_with(path) && matches!(node, Node::File(_)))
            .map(|(at, _)| at.clone())
            .collect()
    }

    fn nodes() -> MutexGuard<'static, BTreeMap<PathBuf, Node>> {
        NODES
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// `path` from the root, with `.` and `..` worked out. Relative paths
    /// start at the root, the page's only working folder.
    fn key(path: &Path) -> PathBuf {
        let mut out = PathBuf::from("/");
        for part in path.components() {
            match part {
                Component::Normal(name) => out.push(name),
                Component::ParentDir => {
                    out.pop();
                }
                Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
            }
        }
        out
    }

    fn not_found(path: &Path) -> io::Error {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} not found", path.display()),
        )
    }

    fn parent_is_dir(nodes: &BTreeMap<PathBuf, Node>, path: &Path) -> bool {
        match path.parent() {
            None => true,
            Some(parent) if parent == Path::new("/") => true,
            Some(parent) => matches!(nodes.get(parent), Some(Node::Dir)),
        }
    }

    fn put(path: &Path, bytes: Vec<u8>) -> io::Result<()> {
        let path = key(path);
        let mut nodes = nodes();
        if !parent_is_dir(&nodes, &path) {
            return Err(not_found(path.parent().unwrap_or(&path)));
        }
        if matches!(nodes.get(&path), Some(Node::Dir)) {
            return Err(io::Error::new(io::ErrorKind::IsADirectory, "is a folder"));
        }
        let bytes = Arc::new(bytes);
        nodes.insert(path.clone(), Node::File(bytes.clone()));
        drop(nodes);
        tell(&[(path, Some(bytes))]);
        Ok(())
    }

    fn get(path: &Path) -> io::Result<Arc<Vec<u8>>> {
        match nodes().get(&key(path)) {
            Some(Node::File(bytes)) => Ok(bytes.clone()),
            Some(Node::Dir) => Err(io::Error::new(io::ErrorKind::IsADirectory, "is a folder")),
            None => Err(not_found(path)),
        }
    }

    pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        get(path.as_ref()).map(|bytes| bytes.as_ref().clone())
    }

    pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
        String::from_utf8(read(path)?)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
    }

    pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
        put(path.as_ref(), contents.as_ref().to_vec())
    }

    pub fn create_dir(path: impl AsRef<Path>) -> io::Result<()> {
        let path = key(path.as_ref());
        let mut nodes = nodes();
        if nodes.contains_key(&path) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "already there",
            ));
        }
        if !parent_is_dir(&nodes, &path) {
            return Err(not_found(&path));
        }
        nodes.insert(path, Node::Dir);
        Ok(())
    }

    pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
        let path = key(path.as_ref());
        let mut nodes = nodes();
        let mut at = PathBuf::from("/");
        for part in path.components().skip(1) {
            at.push(part);
            match nodes.get(&at) {
                Some(Node::Dir) => {}
                Some(Node::File(_)) => {
                    return Err(io::Error::new(
                        io::ErrorKind::NotADirectory,
                        "a file is in the way",
                    ));
                }
                None => {
                    nodes.insert(at.clone(), Node::Dir);
                }
            }
        }
        Ok(())
    }

    pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
        let path = key(path.as_ref());
        let mut nodes = nodes();
        match nodes.get(&path) {
            Some(Node::File(_)) => {
                nodes.remove(&path);
                drop(nodes);
                tell(&[(path, None)]);
                Ok(())
            }
            Some(Node::Dir) => Err(io::Error::new(io::ErrorKind::IsADirectory, "is a folder")),
            None => Err(not_found(&path)),
        }
    }

    /// Removes an empty folder, as `std::fs::remove_dir` does.
    pub fn remove_dir(path: impl AsRef<Path>) -> io::Result<()> {
        let path = key(path.as_ref());
        let mut nodes = nodes();
        match nodes.get(&path) {
            Some(Node::Dir) => {}
            Some(Node::File(_)) => {
                return Err(io::Error::new(io::ErrorKind::NotADirectory, "not a folder"));
            }
            None => return Err(not_found(&path)),
        }
        if nodes.keys().any(|at| at != &path && at.starts_with(&path)) {
            return Err(io::Error::new(
                io::ErrorKind::DirectoryNotEmpty,
                "the folder isn't empty",
            ));
        }
        nodes.remove(&path);
        Ok(())
    }

    pub fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
        let path = key(path.as_ref());
        let mut nodes = nodes();
        if !nodes.contains_key(&path) {
            return Err(not_found(&path));
        }
        let removed: Vec<_> = files_under(&nodes, &path)
            .into_iter()
            .map(|at| (at, None))
            .collect();
        nodes.retain(|at, _| !at.starts_with(&path));
        drop(nodes);
        tell(&removed);
        Ok(())
    }

    pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
        let (from, to) = (key(from.as_ref()), key(to.as_ref()));
        let mut nodes = nodes();
        if !nodes.contains_key(&from) {
            return Err(not_found(&from));
        }
        let moved: Vec<(PathBuf, Node)> = nodes
            .iter()
            .filter(|(at, _)| at.starts_with(&from))
            .map(|(at, node)| (at.clone(), node.clone()))
            .collect();
        nodes.retain(|at, _| !at.starts_with(&from));
        let mut changes = Vec::new();
        for (at, node) in moved {
            let rest = at.strip_prefix(&from).unwrap_or(Path::new(""));
            let place = if rest.as_os_str().is_empty() {
                to.clone()
            } else {
                to.join(rest)
            };
            if let Node::File(bytes) = &node {
                changes.push((at, None));
                changes.push((place.clone(), Some(bytes.clone())));
            }
            nodes.insert(place, node);
        }
        drop(nodes);
        tell(&changes);
        Ok(())
    }

    pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<u64> {
        let bytes = get(from.as_ref())?;
        let len = bytes.len() as u64;
        put(to.as_ref(), bytes.as_ref().clone())?;
        Ok(len)
    }

    pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
        let path = key(path.as_ref());
        if nodes().contains_key(&path) || path == Path::new("/") {
            Ok(path)
        } else {
            Err(not_found(&path))
        }
    }

    pub fn exists(path: impl AsRef<Path>) -> io::Result<bool> {
        Ok(metadata(path).is_ok())
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FileType {
        dir: bool,
    }

    impl FileType {
        pub fn is_dir(&self) -> bool {
            self.dir
        }
        pub fn is_file(&self) -> bool {
            !self.dir
        }
        pub fn is_symlink(&self) -> bool {
            false
        }
    }

    #[derive(Clone, Debug)]
    pub struct Metadata {
        len: u64,
        dir: bool,
    }

    // Like std's, which has no `is_empty` either.
    #[allow(clippy::len_without_is_empty)]
    impl Metadata {
        pub fn len(&self) -> u64 {
            self.len
        }
        pub fn is_dir(&self) -> bool {
            self.dir
        }
        pub fn is_file(&self) -> bool {
            !self.dir
        }
        pub fn is_symlink(&self) -> bool {
            false
        }
        pub fn file_type(&self) -> FileType {
            FileType { dir: self.dir }
        }
        /// In-memory files keep no times.
        pub fn modified(&self) -> io::Result<SystemTime> {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "no file times in a web page",
            ))
        }
        pub fn created(&self) -> io::Result<SystemTime> {
            self.modified()
        }
        pub fn accessed(&self) -> io::Result<SystemTime> {
            self.modified()
        }
    }

    pub fn metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
        let path = key(path.as_ref());
        if path == Path::new("/") {
            return Ok(Metadata { len: 0, dir: true });
        }
        match nodes().get(&path) {
            Some(Node::File(bytes)) => Ok(Metadata {
                len: bytes.len() as u64,
                dir: false,
            }),
            Some(Node::Dir) => Ok(Metadata { len: 0, dir: true }),
            None => Err(not_found(&path)),
        }
    }

    pub fn symlink_metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
        metadata(path)
    }

    #[derive(Debug)]
    pub struct DirEntry {
        path: PathBuf,
        meta: Metadata,
    }

    impl DirEntry {
        pub fn path(&self) -> PathBuf {
            self.path.clone()
        }
        pub fn file_name(&self) -> OsString {
            self.path.file_name().unwrap_or_default().to_owned()
        }
        pub fn metadata(&self) -> io::Result<Metadata> {
            Ok(self.meta.clone())
        }
        pub fn file_type(&self) -> io::Result<FileType> {
            Ok(self.meta.file_type())
        }
    }

    pub struct ReadDir(std::vec::IntoIter<io::Result<DirEntry>>);

    impl Iterator for ReadDir {
        type Item = io::Result<DirEntry>;
        fn next(&mut self) -> Option<Self::Item> {
            self.0.next()
        }
    }

    /// A folder's entries. Their paths keep the folder as it was asked for
    /// (as `std::fs::read_dir` does), so callers can strip it again.
    pub fn read_dir(path: impl AsRef<Path>) -> io::Result<ReadDir> {
        let asked = path.as_ref().to_owned();
        let dir = key(&asked);
        if !metadata(&dir)?.is_dir() {
            return Err(io::Error::new(io::ErrorKind::NotADirectory, "not a folder"));
        }
        let nodes = nodes();
        let entries: Vec<io::Result<DirEntry>> = nodes
            .range(dir.clone()..)
            .skip_while(|(at, _)| **at == dir)
            .take_while(|(at, _)| at.starts_with(&dir))
            .filter(|(at, _)| at.parent() == Some(dir.as_path()))
            .map(|(at, node)| {
                let meta = match node {
                    Node::File(bytes) => Metadata {
                        len: bytes.len() as u64,
                        dir: false,
                    },
                    Node::Dir => Metadata { len: 0, dir: true },
                };
                Ok(DirEntry {
                    path: asked.join(at.file_name().unwrap_or_default()),
                    meta,
                })
            })
            .collect();
        Ok(ReadDir(entries.into_iter()))
    }

    /// An open file: its bytes are read in, and written back on flush and
    /// when it's dropped.
    #[derive(Debug)]
    pub struct File {
        path: PathBuf,
        bytes: Vec<u8>,
        at: usize,
        write: bool,
        append: bool,
    }

    impl File {
        pub fn open(path: impl AsRef<Path>) -> io::Result<File> {
            OpenOptions::new().read(true).open(path)
        }
        pub fn create(path: impl AsRef<Path>) -> io::Result<File> {
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(path)
        }
        pub fn options() -> OpenOptions {
            OpenOptions::new()
        }
        pub fn create_new(path: impl AsRef<Path>) -> io::Result<File> {
            OpenOptions::new().write(true).create_new(true).open(path)
        }
        pub fn metadata(&self) -> io::Result<Metadata> {
            Ok(Metadata {
                len: self.bytes.len() as u64,
                dir: false,
            })
        }
        /// A page is the only one using its files: the lock is always free.
        pub fn try_lock(&self) -> Result<(), TryLockError> {
            Ok(())
        }
        pub fn lock(&self) -> io::Result<()> {
            Ok(())
        }
        pub fn unlock(&self) -> io::Result<()> {
            Ok(())
        }
        /// In-memory files keep no times.
        pub fn set_modified(&self, _time: SystemTime) -> io::Result<()> {
            Ok(())
        }
        pub fn set_len(&mut self, size: u64) -> io::Result<()> {
            self.bytes.resize(size as usize, 0);
            Ok(())
        }
        pub fn sync_all(&self) -> io::Result<()> {
            self.save()
        }
        pub fn sync_data(&self) -> io::Result<()> {
            self.save()
        }
        fn save(&self) -> io::Result<()> {
            if self.write {
                put(&self.path, self.bytes.clone())?;
            }
            Ok(())
        }
    }

    impl Drop for File {
        fn drop(&mut self) {
            let _ = self.save();
        }
    }

    impl Read for File {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let rest = self.bytes.get(self.at..).unwrap_or(&[]);
            let n = rest.len().min(buf.len());
            buf[..n].copy_from_slice(&rest[..n]);
            self.at += n;
            Ok(n)
        }
    }

    impl Write for File {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if !self.write {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "opened to read",
                ));
            }
            if self.append {
                self.at = self.bytes.len();
            }
            let end = self.at + buf.len();
            if self.bytes.len() < end {
                self.bytes.resize(end, 0);
            }
            self.bytes[self.at..end].copy_from_slice(buf);
            self.at = end;
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            self.save()
        }
    }

    impl Seek for File {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            let at = match pos {
                SeekFrom::Start(n) => n as i64,
                SeekFrom::End(n) => self.bytes.len() as i64 + n,
                SeekFrom::Current(n) => self.at as i64 + n,
            };
            if at < 0 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "before the start",
                ));
            }
            self.at = at as usize;
            Ok(self.at as u64)
        }
    }

    /// `std::fs::TryLockError`'s cases.
    #[derive(Debug)]
    pub enum TryLockError {
        Error(io::Error),
        WouldBlock,
    }

    #[derive(Clone, Debug, Default)]
    pub struct OpenOptions {
        read: bool,
        write: bool,
        append: bool,
        truncate: bool,
        create: bool,
        create_new: bool,
    }

    impl OpenOptions {
        pub fn new() -> Self {
            Self::default()
        }
        pub fn read(&mut self, on: bool) -> &mut Self {
            self.read = on;
            self
        }
        pub fn write(&mut self, on: bool) -> &mut Self {
            self.write = on;
            self
        }
        pub fn append(&mut self, on: bool) -> &mut Self {
            self.append = on;
            self.write |= on;
            self
        }
        pub fn truncate(&mut self, on: bool) -> &mut Self {
            self.truncate = on;
            self
        }
        pub fn create(&mut self, on: bool) -> &mut Self {
            self.create = on;
            self
        }
        pub fn create_new(&mut self, on: bool) -> &mut Self {
            self.create_new = on;
            self
        }
        pub fn open(&self, path: impl AsRef<Path>) -> io::Result<File> {
            let path = key(path.as_ref());
            let found = get(&path);
            let bytes = match found {
                Ok(_) if self.create_new => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "already there",
                    ));
                }
                Ok(bytes) if !self.truncate => bytes.as_ref().clone(),
                Ok(_) => Vec::new(),
                Err(err)
                    if err.kind() == io::ErrorKind::NotFound
                        && (self.create || self.create_new) =>
                {
                    put(&path, Vec::new())?;
                    Vec::new()
                }
                Err(err) => return Err(err),
            };
            Ok(File {
                path,
                bytes,
                at: 0,
                write: self.write,
                append: self.append,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::memory as fs;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::path::Path;

    // The in-memory files are one global set: each test keeps to its own
    // folder.

    #[test]
    fn files_written_read_back_and_listed() {
        fs::create_dir_all("/listed/a/b").unwrap();
        fs::write("/listed/a/one.txt", "one").unwrap();
        fs::write("/listed/a/b/two.bin", [2u8, 2]).unwrap();
        assert_eq!(fs::read_to_string("/listed/a/one.txt").unwrap(), "one");
        assert_eq!(fs::read("/listed/a/./b/../b/two.bin").unwrap(), vec![2, 2]);
        let mut names: Vec<_> = fs::read_dir("/listed/a")
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["b", "one.txt"]);
        let entry = fs::read_dir("listed/a/b").unwrap().next().unwrap().unwrap();
        assert_eq!(entry.path(), Path::new("listed/a/b/two.bin"));
        assert_eq!(entry.metadata().unwrap().len(), 2);
        assert!(fs::metadata("/listed/a/b").unwrap().is_dir());
    }

    /// A kept folder's changes reach its keeper: writes (also through an
    /// open file), removals, renames, and nothing outside it.
    #[test]
    fn a_kept_folders_changes_reach_its_keeper() {
        use std::sync::{Arc, Mutex};
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = seen.clone();
        fs::keep("/kept", move |change| {
            log.lock().unwrap().push(match change {
                fs::Change::Wrote(path, bytes) => {
                    format!("wrote {} {}", path.display(), bytes.len())
                }
                fs::Change::Removed(path) => format!("removed {}", path.display()),
            })
        });
        fs::create_dir_all("/kept/saves").unwrap();
        fs::create_dir_all("/not-kept").unwrap();
        fs::write("/kept/saves/one.json", "{}").unwrap();
        fs::write("/not-kept/two.json", "{}").unwrap();
        let mut file = fs::File::create("/kept/saves/log.txt").unwrap();
        file.write_all(b"abc").unwrap();
        drop(file);
        fs::rename("/kept/saves/one.json", "/kept/saves/renamed.json").unwrap();
        fs::remove_file("/kept/saves/log.txt").unwrap();
        fs::remove_dir_all("/kept").unwrap();
        assert_eq!(
            *seen.lock().unwrap(),
            [
                "wrote /kept/saves/one.json 2",
                "wrote /kept/saves/log.txt 0",
                "wrote /kept/saves/log.txt 3",
                "removed /kept/saves/one.json",
                "wrote /kept/saves/renamed.json 2",
                "removed /kept/saves/log.txt",
                "removed /kept/saves/renamed.json",
            ]
        );
    }

    #[test]
    fn a_file_needs_its_folder() {
        let err = fs::write("/missing-folder/file.txt", "x").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
        fs::create_dir("/needs").unwrap();
        assert!(fs::create_dir("/needs").is_err());
        fs::write("/needs/file.txt", "x").unwrap();
        assert!(fs::create_dir_all("/needs/file.txt/inside").is_err());
    }

    #[test]
    fn removing_files_and_folders() {
        fs::create_dir_all("/removed/full").unwrap();
        fs::write("/removed/full/file", "x").unwrap();
        assert!(fs::remove_file("/removed/full").is_err());
        assert!(fs::remove_dir("/removed/full").is_err());
        fs::remove_file("/removed/full/file").unwrap();
        assert!(fs::metadata("/removed/full/file").is_err());
        fs::remove_dir("/removed/full").unwrap();
        fs::write("/removed/again", "x").unwrap();
        fs::remove_dir_all("/removed").unwrap();
        assert!(fs::metadata("/removed/again").is_err());
        assert!(fs::exists("/removed").is_ok_and(|there| !there));
    }

    #[test]
    fn renaming_a_folder_moves_what_is_in_it() {
        fs::create_dir_all("/renamed/from/inner").unwrap();
        fs::write("/renamed/from/inner/file", "moved").unwrap();
        fs::rename("/renamed/from", "/renamed/to").unwrap();
        assert_eq!(
            fs::read_to_string("/renamed/to/inner/file").unwrap(),
            "moved"
        );
        assert!(fs::metadata("/renamed/from").is_err());
        assert_eq!(
            fs::copy("/renamed/to/inner/file", "/renamed/copy").unwrap(),
            5
        );
        assert_eq!(fs::read("/renamed/copy").unwrap(), b"moved");
    }

    #[test]
    fn open_files_read_write_seek_and_save() {
        fs::create_dir("/opened").unwrap();
        {
            let mut file = fs::File::create("/opened/log").unwrap();
            file.write_all(b"hello").unwrap();
        }
        assert_eq!(fs::read("/opened/log").unwrap(), b"hello");
        {
            let mut file = fs::OpenOptions::new()
                .append(true)
                .open("/opened/log")
                .unwrap();
            file.write_all(b" world").unwrap();
            file.flush().unwrap();
        }
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/opened/log")
            .unwrap();
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        assert_eq!(text, "hello world");
        file.seek(SeekFrom::Start(0)).unwrap();
        file.write_all(b"J").unwrap();
        drop(file);
        assert_eq!(fs::read_to_string("/opened/log").unwrap(), "Jello world");
        assert!(fs::File::create_new("/opened/log").is_err());
        assert!(fs::File::open("/opened/none").is_err());
        let mut read_only = fs::File::open("/opened/log").unwrap();
        assert!(read_only.write(b"x").is_err());
    }
}
