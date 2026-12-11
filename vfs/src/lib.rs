#![no_std]
//! Small shared RAM filesystem for the first RUST-OS storage milestone.
//! The API is architecture-neutral and can later be backed by a block device.

use core::sync::atomic::{AtomicBool, Ordering};

pub const MAX_NODES: usize = 48;
pub const MAX_PATH: usize = 127;
pub const MAX_FILE_SIZE: usize = 1024;
pub const MAX_NAME: usize = 31;

// Avoid libc/compiler-rt memcmp in the freestanding kernel image.
fn bytes_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() { return false; }
    let mut index = 0usize;
    while index < left.len() {
        if left[index] != right[index] { return false; }
        index += 1;
    }
    true
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeKind { Directory, File }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FsError {
    NotInitialized,
    InvalidPath,
    NameTooLong,
    NotFound,
    AlreadyExists,
    NotDirectory,
    IsDirectory,
    DirectoryNotEmpty,
    NoSpace,
    FileTooLarge,
    BufferTooSmall,
}

#[derive(Clone, Copy)]
struct Node {
    used: bool,
    kind: NodeKind,
    path: [u8; MAX_PATH + 1],
    path_len: u8,
    data_len: u16,
    data: [u8; MAX_FILE_SIZE],
}
impl Node {
    const EMPTY: Self = Self {
        used: false, kind: NodeKind::File, path: [0; MAX_PATH + 1],
        path_len: 0, data_len: 0, data: [0; MAX_FILE_SIZE],
    };
}

pub struct FileSystem { nodes: [Node; MAX_NODES], initialized: bool }
impl FileSystem {
    pub const fn new() -> Self { Self { nodes: [Node::EMPTY; MAX_NODES], initialized: false } }

    pub fn format(&mut self) -> Result<(), FsError> {
        self.nodes = [Node::EMPTY; MAX_NODES];
        self.nodes[0].used = true;
        self.nodes[0].kind = NodeKind::Directory;
        self.nodes[0].path[0] = b'/';
        self.nodes[0].path_len = 1;
        self.initialized = true;
        for path in [
            "/System", "/Programs", "/Users", "/Users/User",
            "/Users/User/Desktop", "/Users/User/Downloads",
            "/Users/User/Documents", "/Temp",
        ] { self.mkdir(path)?; }
        Ok(())
    }

    fn ensure_ready(&self) -> Result<(), FsError> {
        if self.initialized { Ok(()) } else { Err(FsError::NotInitialized) }
    }

    fn find(&self, path: &[u8]) -> Option<usize> {
        self.nodes.iter().position(|node| node.used
            && node.path_len as usize == path.len()
            && bytes_equal(&node.path[..path.len()], path))
    }

    fn parent_path<'a>(path: &'a [u8]) -> &'a [u8] {
        if bytes_equal(path, b"/") { return b""; }
        match path.iter().rposition(|b| *b == b'/') {
            Some(0) => b"/",
            Some(index) => &path[..index],
            None => b"",
        }
    }

    fn basename<'a>(path: &'a [u8]) -> &'a [u8] {
        if bytes_equal(path, b"/") { return b"/"; }
        match path.iter().rposition(|b| *b == b'/') {
            Some(index) => &path[index + 1..],
            None => path,
        }
    }

    fn validate_path(path: &str) -> Result<&[u8], FsError> {
        let bytes = path.as_bytes();
        if bytes.is_empty() || bytes[0] != b'/' || bytes.len() > MAX_PATH
            || (bytes.len() > 1 && bytes[bytes.len()-1] == b'/') {
            return Err(FsError::InvalidPath);
        }
        if bytes_equal(bytes, b"/") { return Ok(bytes); }
        let mut start = 1usize;
        let mut i = 1usize;
        while i <= bytes.len() {
            if i == bytes.len() || bytes[i] == b'/' {
                let part = &bytes[start..i];
                if part.is_empty() || bytes_equal(part, b".") || bytes_equal(part, b"..") { return Err(FsError::InvalidPath); }
                if part.len() > MAX_NAME { return Err(FsError::NameTooLong); }
                if !part.iter().all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'.'|b'_'|b'-')) {
                    return Err(FsError::InvalidPath);
                }
                start = i + 1;
            }
            i += 1;
        }
        Ok(bytes)
    }

    fn insert(&mut self, path: &[u8], kind: NodeKind) -> Result<usize, FsError> {
        if self.find(path).is_some() { return Err(FsError::AlreadyExists); }
        let parent = Self::parent_path(path);
        let parent_index = self.find(parent).ok_or(FsError::NotFound)?;
        if self.nodes[parent_index].kind != NodeKind::Directory { return Err(FsError::NotDirectory); }
        let slot = self.nodes.iter().position(|node| !node.used).ok_or(FsError::NoSpace)?;
        let node = &mut self.nodes[slot];
        node.used = true;
        node.kind = kind;
        for (index, byte) in path.iter().enumerate() { node.path[index] = *byte; }
        node.path_len = path.len() as u8;
        Ok(slot)
    }

    pub fn mkdir(&mut self, path: &str) -> Result<(), FsError> {
        self.ensure_ready()?;
        let path = Self::validate_path(path)?;
        if bytes_equal(path, b"/") { return Err(FsError::AlreadyExists); }
        self.insert(path, NodeKind::Directory)?;
        Ok(())
    }

    pub fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        self.ensure_ready()?;
        if data.len() > MAX_FILE_SIZE { return Err(FsError::FileTooLarge); }
        let path = Self::validate_path(path)?;
        if bytes_equal(path, b"/") { return Err(FsError::IsDirectory); }
        let index = match self.find(path) {
            Some(index) => {
                if self.nodes[index].kind == NodeKind::Directory { return Err(FsError::IsDirectory); }
                index
            }
            None => self.insert(path, NodeKind::File)?,
        };
        let node = &mut self.nodes[index];
        for (index, byte) in data.iter().enumerate() { node.data[index] = *byte; }
        for byte in node.data[data.len()..].iter_mut() { *byte = 0; }
        node.data_len = data.len() as u16;
        Ok(())
    }

    pub fn read_file(&self, path: &str, output: &mut [u8]) -> Result<usize, FsError> {
        self.ensure_ready()?;
        let path = Self::validate_path(path)?;
        let index = self.find(path).ok_or(FsError::NotFound)?;
        let node = &self.nodes[index];
        if node.kind == NodeKind::Directory { return Err(FsError::IsDirectory); }
        let len = node.data_len as usize;
        if output.len() < len { return Err(FsError::BufferTooSmall); }
        for index in 0..len { output[index] = node.data[index]; }
        Ok(len)
    }

    pub fn remove(&mut self, path: &str) -> Result<(), FsError> {
        self.ensure_ready()?;
        let path = Self::validate_path(path)?;
        if bytes_equal(path, b"/") { return Err(FsError::InvalidPath); }
        let index = self.find(path).ok_or(FsError::NotFound)?;
        if self.nodes[index].kind == NodeKind::Directory {
            if self.nodes.iter().any(|node| node.used && node.path_len as usize > path.len()
                && bytes_equal(&node.path[..path.len()], path) && node.path[path.len()] == b'/') {
                return Err(FsError::DirectoryNotEmpty);
            }
        }
        self.nodes[index] = Node::EMPTY;
        Ok(())
    }

    pub fn list_entry(
        &self,
        path: &str,
        ordinal: usize,
        name_output: &mut [u8; MAX_NAME],
        name_len_output: &mut usize,
        kind_output: &mut NodeKind,
        size_output: &mut u16,
    ) -> bool {
        if !self.initialized { return false; }
        let path = match Self::validate_path(path) { Ok(path) => path, Err(_) => return false };
        let parent_index = match self.find(path) { Some(index) => index, None => return false };
        if self.nodes[parent_index].kind != NodeKind::Directory { return false; }
        let mut count = 0usize;
        let mut index = 0usize;
        while index < MAX_NODES {
            let node = &self.nodes[index];
            if node.used {
                let full = &node.path[..node.path_len as usize];
                if !bytes_equal(full, path) && bytes_equal(Self::parent_path(full), path) {
                    if count == ordinal {
                        let name = Self::basename(full);
                        let mut byte_index = 0usize;
                        while byte_index < name.len() {
                            name_output[byte_index] = name[byte_index];
                            byte_index += 1;
                        }
                        *name_len_output = name.len();
                        *kind_output = node.kind;
                        *size_output = node.data_len;
                        return true;
                    }
                    count += 1;
                }
            }
            index += 1;
        }
        false
    }
    pub fn exists(&self, path: &str) -> bool {
        Self::validate_path(path).ok().and_then(|p| self.find(p)).is_some()
    }
}

static LOCK: AtomicBool = AtomicBool::new(false);
static mut FILE_SYSTEM: FileSystem = FileSystem::new();

struct Guard { restore_interrupts: bool }
impl Guard {
    fn acquire() -> Self {
        // Keep the filesystem critical section atomic with respect to local
        // IRQ handlers as well as other CPUs. The current kernels are
        // single-core, but this also avoids an IRQ observing a half-updated FS.
        let flags: usize;
        #[cfg(target_arch = "x86_64")]
        unsafe { core::arch::asm!("pushfq", "pop {}", "cli", out(reg) flags, options(preserves_flags)); }
        #[cfg(target_arch = "x86")]
        unsafe { core::arch::asm!("pushfd", "pop {}", "cli", out(reg) flags, options(preserves_flags)); }
        while LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        Self { restore_interrupts: flags & (1 << 9) != 0 }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        LOCK.store(false, Ordering::Release);
        if self.restore_interrupts {
            unsafe { core::arch::asm!("sti", options(nomem, nostack, preserves_flags)); }
        }
    }
}
pub fn initialize() -> Result<(), FsError> {
    let _guard = Guard::acquire();
    // SAFETY: all global filesystem access is serialized by LOCK.
    unsafe { (&mut *core::ptr::addr_of_mut!(FILE_SYSTEM)).format() }
}
pub fn mkdir(path: &str) -> Result<(), FsError> {
    let _guard = Guard::acquire();
    unsafe { (&mut *core::ptr::addr_of_mut!(FILE_SYSTEM)).mkdir(path) }
}
pub fn write_file(path: &str, data: &[u8]) -> Result<(), FsError> {
    let _guard = Guard::acquire();
    unsafe { (&mut *core::ptr::addr_of_mut!(FILE_SYSTEM)).write_file(path, data) }
}
pub fn read_file(path: &str, output: &mut [u8]) -> Result<usize, FsError> {
    let _guard = Guard::acquire();
    unsafe { (&*core::ptr::addr_of!(FILE_SYSTEM)).read_file(path, output) }
}
pub fn remove(path: &str) -> Result<(), FsError> {
    let _guard = Guard::acquire();
    unsafe { (&mut *core::ptr::addr_of_mut!(FILE_SYSTEM)).remove(path) }
}
pub fn list_entry(
    path: &str,
    ordinal: usize,
    name_output: &mut [u8; MAX_NAME],
    name_len_output: &mut usize,
    kind_output: &mut NodeKind,
    size_output: &mut u16,
) -> bool {
    let _guard = Guard::acquire();
    unsafe { (&*core::ptr::addr_of!(FILE_SYSTEM)).list_entry(path, ordinal, name_output, name_len_output, kind_output, size_output) }
}
pub fn exists(path: &str) -> bool {
    let _guard = Guard::acquire();
    unsafe { (&*core::ptr::addr_of!(FILE_SYSTEM)).exists(path) }
}

#[cfg(test)]
extern crate std;
#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;

    #[test]
    fn formats_expected_user_and_program_directories() {
        let mut fs = FileSystem::new();
        fs.format().unwrap();
        for path in ["/System", "/Programs", "/Users/User/Desktop", "/Users/User/Downloads",
            "/Users/User/Documents", "/Temp"] { assert!(fs.exists(path), "{path}"); }
    }
    #[test]
    fn creates_reads_overwrites_and_removes_files() {
        let mut fs = FileSystem::new();
        fs.format().unwrap();
        fs.write_file("/Users/User/Desktop/hello.lnk", b"package=org.example.hello").unwrap();
        let mut data = [0; 64];
        let len = fs.read_file("/Users/User/Desktop/hello.lnk", &mut data).unwrap();
        assert_eq!(&data[..len], b"package=org.example.hello");
        fs.write_file("/Users/User/Desktop/hello.lnk", b"updated").unwrap();
        let len = fs.read_file("/Users/User/Desktop/hello.lnk", &mut data).unwrap();
        assert_eq!(&data[..len], b"updated");
        fs.remove("/Users/User/Desktop/hello.lnk").unwrap();
        assert!(!fs.exists("/Users/User/Desktop/hello.lnk"));
    }
    #[test]
    fn rejects_traversal_and_noncanonical_paths() {
        let mut fs = FileSystem::new();
        fs.format().unwrap();
        for path in ["/../escape", "/Programs/../../escape", "/Programs//x", "/Programs/../x", "relative"] {
            assert_eq!(fs.write_file(path, b"x"), Err(FsError::InvalidPath));
        }
    }
    #[test]
    fn enforces_directory_rules_and_parent_existence() {
        let mut fs = FileSystem::new();
        fs.format().unwrap();
        assert_eq!(fs.mkdir("/missing/child"), Err(FsError::NotFound));
        fs.write_file("/Programs/app", b"bin").unwrap();
        assert_eq!(fs.mkdir("/Programs/app/child"), Err(FsError::NotDirectory));
        assert_eq!(fs.remove("/Programs"), Err(FsError::DirectoryNotEmpty));
        assert_eq!(fs.remove("/Programs/app"), Ok(()));
        assert_eq!(fs.remove("/Programs"), Ok(()));
    }
    #[test]
    fn directory_listing_returns_only_direct_children() {
        let mut fs = FileSystem::new();
        fs.format().unwrap();
        fs.mkdir("/Programs/paint").unwrap();
        fs.write_file("/Programs/paint/manifest", b"native").unwrap();
        let mut name = [0u8; MAX_NAME];
        let mut name_len = 0usize;
        let mut kind = NodeKind::File;
        let mut size = 0u16;
        assert!(fs.list_entry("/Programs", 0, &mut name, &mut name_len, &mut kind, &mut size));
        assert_eq!(&name[..name_len], b"paint");
        assert_eq!(kind, NodeKind::Directory);
        assert!(!fs.list_entry("/Programs", 1, &mut name, &mut name_len, &mut kind, &mut size));
    }
    #[test]
    fn enforces_file_size_and_output_capacity() {
        let mut fs = FileSystem::new();
        fs.format().unwrap();
        assert_eq!(fs.write_file("/Programs/big", &vec![0; MAX_FILE_SIZE + 1]), Err(FsError::FileTooLarge));
        fs.write_file("/Programs/small", b"12345").unwrap();
        assert_eq!(fs.read_file("/Programs/small", &mut [0; 2]), Err(FsError::BufferTooSmall));
    }
}
