# RUST-OS application layout and package format

**Status:** shared package metadata and RAM filesystem implemented in both
kernels; persistent storage, Explorer UI, Installer UI, archive extraction,
WebView download integration and native process launching remain future work.

## Filesystem layout

The user-facing layout is shared by x86_64 and i686:

- `/System/` — kernel, drivers and system libraries.
- `/Programs/<package-id>/` — installed application files.
- `/Users/User/Desktop/` — desktop shortcut files only.
- `/Users/User/Downloads/` — downloaded package files.
- `/Users/User/Documents/` — user documents.
- `/Temp/` — temporary working files.

Removing a desktop shortcut must not uninstall its application. Uninstalling
must remove the package directory and shortcuts registered to that package.
User documents and application settings should be kept separate from program
binaries so upgrades and removal do not erase user data.

## Native package manifest v1

A package manifest is UTF-8 text with this exact header and required fields:

```text
RUSTOS-PACKAGE/1
id=org.example.paint
name=Paint
version=1.0.0
arch=any
entry=bin/paint.elf
```

Supported architecture tags are `any`, `x86_64` and `i686`. The package
identifier is lowercase ASCII reverse-DNS-style text. The entry path is
relative to the package directory; absolute paths, backslashes, empty path
components, `.` and `..` components are rejected.

The shared `rust-os-vfs` crate currently supplies a bounded RAM filesystem.
A future archive container must carry this manifest and payload files, and the
Installer must validate every archive member path before writing anything.
Package installation must be transactional: stage files under `/Temp/`, verify
the whole package, then atomically publish it under `/Programs/`.

## Desktop shortcuts

A shortcut in `/Users/User/Desktop/` is a reference to an installed package
and its manifest entry, not a copy of the executable. Explorer should display
installed packages from `/Programs/` and shortcuts from the Desktop directory.
Deleting a shortcut only removes the reference.

## Executable compatibility and trust

The first package format is for native RUST-OS applications. A Windows PE
`.exe` is not natively executable on this kernel; supporting it requires a
separate compatibility runtime and must never be implied by the package
installer. Downloaded packages should be confirmed and validated before
installation or execution. Archive path traversal and untrusted automatic
execution must be blocked.
