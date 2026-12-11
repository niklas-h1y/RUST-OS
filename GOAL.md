# RUST OS — Project Goal

## Vision

Build a usable desktop operating system primarily in **Rust**. Keep assembly code to an absolute minimum, using Rust for the kernel, system components, desktop environment, and applications wherever practical.

## Desktop experience

Create a clean graphical desktop with a taskbar and system status indicators.

The desktop should include icons/launchers for:

- **Files** — a graphical file explorer.
- **Browser** — a web browser.
- **Terminal** — a command-line terminal.
- **Settings** — system and desktop configuration.
- **App Installer** — a graphical application manager.

### Desktop icons

- The default desktop icon size should be **75 × 75 pixels**.
- Users must be able to change icon size through **Settings**.
- Keep the desktop visually clear and usable at different icon sizes.
- Support an organized desktop layout; whether icons are freely positioned or arranged in a fixed grid can be finalized during implementation.

## Applications and system features

### File explorer
Provide a native graphical file manager for browsing and managing files and directories.

### Web browser
Provide a native browser application for accessing websites.

### Terminal
Provide a terminal application for running shell commands and interacting with the operating system.

### Settings
Provide a central settings application, including desktop appearance options such as icon size.

### App Installer
Provide a graphical program installer/application manager. The intended experience should let users discover available applications and install, update, and uninstall them. The package/application format and repository mechanism will be designed to fit the OS architecture.

## Development principles

- Prefer **Rust** over other implementation languages.
- Use as little assembly as reasonably possible, limited to low-level boot or architecture-specific necessities.
- Build on the repository's existing architecture rather than replacing working components without a reason.
- Implement features incrementally and keep the system buildable and testable.
- Document important design decisions and development progress.

## Repository workflow

The project is maintained in the `niklas-h1y/RUST-OS` GitHub repository. Requested repository changes should be committed directly to the **`main`** branch, not submitted as pull requests or placed on a separate branch, unless the project owner later requests otherwise.

## Overall target

Deliver a coherent Rust-based operating system with a graphical desktop, adjustable 75 × 75 pixel default icons, and native Files, Browser, Terminal, Settings, and App Installer applications.
