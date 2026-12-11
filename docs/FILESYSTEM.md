# RUST-OS filesystem

## Current implementation

RUST-OS now has a shared, architecture-neutral RAM filesystem crate
(`rust-os-vfs`) linked into both the x86_64 and i686 kernels.

The initial filesystem is formatted at boot with:

- `/System`
- `/Programs`
- `/Users/User/Desktop`
- `/Users/User/Downloads`
- `/Users/User/Documents`
- `/Temp`

It supports directories, file creation, file reads and writes, deletion,
directory listing, overwrite, and path validation. Paths must be absolute and
canonical. Empty components, `.`, `..`, backslashes, and invalid characters
are rejected. Directories cannot be removed while they contain children.

## Initial limits

This is intentionally a small RAM filesystem, not persistent disk storage:

- 48 filesystem nodes total (directories and files).
- 1,024 bytes maximum per file.
- 127 bytes maximum path.
- 31 bytes maximum path component.

All contents are lost on reboot. This stage does not yet include ATA/AHCI/NVMe
drivers, a partition parser, FAT, or persistent on-disk metadata. The API is
kept independent of the storage backend so a block-device-backed filesystem
can replace or sit beneath it later.

## Shell commands

- `ls [path]` — list a directory (defaults to `/`).
- `mkdir /path` — create a directory whose parent exists.
- `touch /path` — create an empty file.
- `write /path text` — create or overwrite a text file.
- `cat /path` — display a text file.
- `rm /path` — remove a file or an empty directory.

The same commands and filesystem API are available on both architectures.
