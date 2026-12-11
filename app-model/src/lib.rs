#![no_std]
//! Shared application/package metadata and filesystem layout for both kernels.
//!
//! This crate defines policy and validation only. Filesystem I/O, archive
//! extraction, process execution and GUI installation remain kernel/services
//! work and are deliberately not simulated here.

pub const PACKAGE_FORMAT_MAGIC: &str = "RUSTOS-PACKAGE/1";
pub const MAX_MANIFEST_BYTES: usize = 4096;
pub const MAX_FIELD_BYTES: usize = 256;

pub const ROOT_DIR: &str = "/";
pub const SYSTEM_DIR: &str = "/System";
pub const PROGRAMS_DIR: &str = "/Programs";
pub const USERS_DIR: &str = "/Users";
pub const DEFAULT_USER_DIR: &str = "/Users/User";
pub const DESKTOP_DIR: &str = "/Users/User/Desktop";
pub const DOWNLOADS_DIR: &str = "/Users/User/Downloads";
pub const DOCUMENTS_DIR: &str = "/Users/User/Documents";
pub const TEMP_DIR: &str = "/Temp";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Architecture {
    Any,
    X86_64,
    I686,
}

impl Architecture {
    pub const fn supports(self, target: Architecture) -> bool {
        matches!(self, Self::Any) || self as u8 == target as u8
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackageManifest<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    pub architecture: Architecture,
    /// Relative path inside the installed package directory.
    pub entry: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ManifestError {
    TooLarge,
    MissingHeader,
    InvalidLine,
    UnknownField,
    DuplicateField,
    MissingField,
    InvalidId,
    InvalidName,
    InvalidVersion,
    InvalidArchitecture,
    InvalidEntry,
}

/// Parse the strict, line-oriented RUSTOS-PACKAGE/1 manifest.
///
/// Example:
/// RUSTOS-PACKAGE/1
/// id=org.example.paint
/// name=Paint
/// version=1.0.0
/// arch=any
/// entry=bin/paint.elf
///
/// Unknown and duplicate fields are rejected so misspelled security-relevant
/// metadata cannot silently fall back to defaults.
pub fn parse_manifest(input: &str) -> Result<PackageManifest<'_>, ManifestError> {
    if input.len() > MAX_MANIFEST_BYTES { return Err(ManifestError::TooLarge); }
    let mut lines = input.lines();
    if lines.next() != Some(PACKAGE_FORMAT_MAGIC) {
        return Err(ManifestError::MissingHeader);
    }

    let mut id = None;
    let mut name = None;
    let mut version = None;
    let mut arch = None;
    let mut entry = None;

    for raw in lines {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        if line.len() > MAX_FIELD_BYTES { return Err(ManifestError::InvalidLine); }
        let (key, value) = line.split_once('=').ok_or(ManifestError::InvalidLine)?;
        if value.is_empty() || value.trim() != value { return Err(ManifestError::InvalidLine); }
        let slot = match key {
            "id" => &mut id,
            "name" => &mut name,
            "version" => &mut version,
            "arch" => &mut arch,
            "entry" => &mut entry,
            _ => return Err(ManifestError::UnknownField),
        };
        if slot.replace(value).is_some() { return Err(ManifestError::DuplicateField); }
    }

    let id = id.ok_or(ManifestError::MissingField)?;
    let name = name.ok_or(ManifestError::MissingField)?;
    let version = version.ok_or(ManifestError::MissingField)?;
    let arch = arch.ok_or(ManifestError::MissingField)?;
    let entry = entry.ok_or(ManifestError::MissingField)?;

    if !valid_package_id(id) { return Err(ManifestError::InvalidId); }
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return Err(ManifestError::InvalidName);
    }
    if !valid_version(version) { return Err(ManifestError::InvalidVersion); }
    let architecture = match arch {
        "any" => Architecture::Any,
        "x86_64" => Architecture::X86_64,
        "i686" => Architecture::I686,
        _ => return Err(ManifestError::InvalidArchitecture),
    };
    if !valid_relative_path(entry) { return Err(ManifestError::InvalidEntry); }

    Ok(PackageManifest { id, name, version, architecture, entry })
}

/// Package identifiers are reverse-DNS-like lowercase ASCII names.
pub const fn valid_package_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 { return false; }
    let mut i = 0;
    let mut segment_start = true;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'.' {
            if segment_start || i + 1 == bytes.len() { return false; }
            segment_start = true;
        } else if (b >= b'a' && b <= b'z') || (b >= b'0' && b <= b'9') || b == b'-' {
            if segment_start && b == b'-' { return false; }
            segment_start = false;
        } else {
            return false;
        }
        i += 1;
    }
    true
}

/// Accept a safe package-relative path; reject traversal and platform-specific
/// separators. This is validation, not a substitute for filesystem checks.
pub const fn valid_relative_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    if bytes.is_empty() || bytes.len() > 240 || bytes[0] == b'/' || bytes[0] == b'\\' {
        return false;
    }
    let mut component_start = 0usize;
    let mut i = 0usize;
    while i <= bytes.len() {
        if i == bytes.len() || bytes[i] == b'/' {
            let len = i - component_start;
            if len == 0 || (len == 1 && bytes[component_start] == b'.')
                || (len == 2 && bytes[component_start] == b'.' && bytes[component_start + 1] == b'.') {
                return false;
            }
            component_start = i + 1;
        } else {
            let b = bytes[i];
            if !((b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z')
                || (b >= b'0' && b <= b'9') || b == b'.' || b == b'_' || b == b'-') {
                return false;
            }
        }
        i += 1;
    }
    true
}

fn valid_version(version: &str) -> bool {
    !version.is_empty() && version.len() <= 32
        && version.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::format;
    use super::*;

    const VALID: &str = "RUSTOS-PACKAGE/1\nid=org.example.paint\nname=Paint\nversion=1.2.0\narch=any\nentry=bin/paint.elf\n";

    #[test]
    fn parses_package_and_checks_architecture() {
        let p = parse_manifest(VALID).unwrap();
        assert_eq!(p.id, "org.example.paint");
        assert_eq!(p.entry, "bin/paint.elf");
        assert!(p.architecture.supports(Architecture::I686));
        assert!(p.architecture.supports(Architecture::X86_64));
    }

    #[test]
    fn rejects_path_traversal_and_absolute_entries() {
        for path in ["../escape", "bin/../../escape", "/bin/app", "bin\\app"] {
            let manifest = VALID.replace("bin/paint.elf", path);
            assert_eq!(parse_manifest(&manifest), Err(ManifestError::InvalidEntry));
        }
        assert_eq!(parse_manifest(&VALID.replace("bin/paint.elf", "")), Err(ManifestError::InvalidLine));
    }

    #[test]
    fn rejects_duplicate_unknown_and_malformed_fields() {
        assert_eq!(parse_manifest(&format!("{}id=org.example.other\n", VALID)), Err(ManifestError::DuplicateField));
        assert_eq!(parse_manifest(&format!("{}run-as=root\n", VALID)), Err(ManifestError::UnknownField));
        assert_eq!(parse_manifest("RUSTOS-PACKAGE/1\nid org.example\n"), Err(ManifestError::InvalidLine));
    }

    #[test]
    fn validates_identifiers_and_architecture_tags() {
        assert!(!valid_package_id("Org.Example.App"));
        assert!(!valid_package_id("org..app"));
        assert!(!valid_package_id("../escape"));
        let only64 = VALID.replace("arch=any", "arch=x86_64");
        let p = parse_manifest(&only64).unwrap();
        assert!(p.architecture.supports(Architecture::X86_64));
        assert!(!p.architecture.supports(Architecture::I686));
    }

    #[test]
    fn path_layout_is_shared_and_stable() {
        assert_eq!(PROGRAMS_DIR, "/Programs");
        assert_eq!(DESKTOP_DIR, "/Users/User/Desktop");
        assert_eq!(DOWNLOADS_DIR, "/Users/User/Downloads");
    }
}
