# RUST-OS Contributor Rules (Mandatory)

These rules apply to every human contributor, AI assistant, agent, automation, and future chat session working on this repository. Read this file before inspecting, planning, editing, testing, committing, or pushing anything.

## 1. Repository and branch
- The only project repository is niklas-h1y/RUST-OS.
- Make requested changes directly on the existing main branch.
- Push/commit straight to main. Do not create feature branches, forks, or pull requests unless the repository owner explicitly changes this rule.
- Inspect the current main head before writing. Never overwrite newer commits or force-push.
- Keep commits focused and use descriptive commit messages.

## 2. Strict source provenance
- Do not fetch, clone, download, copy, import, upload, or otherwise obtain files from any other Git repository.
- Do not upload files originating from another repository into this repository.
- Do not copy source code, assets, fonts, artwork, binaries, or documentation from another OS or repository.
- Write original RUST-OS implementation code. External technical documentation may be consulted for hardware/protocol specifications, but implementation must be original.
- Review every proposed dependency for licensing, no_std compatibility, architecture support, maintenance, size, and impact on the Rust-first design.

## 3. Rust source percentage — hard constraint
- Tracked implementation source must remain strictly above 79.99% Rust (80.00% or higher), measured by non-empty source lines.
- The repository currently targets approximately 92% Rust. Preserve that strong baseline; do not treat 80% as a target to approach.
- Run: rustc tools/check_rust_ratio.rs -o /tmp/check-rust-ratio && /tmp/check-rust-ratio.
- Run the checker after every source-language change and before every commit/push.
- Keep assembly limited to essential firmware/CPU boundaries. Implement drivers, interrupt dispatch, protocols, desktop logic, tests and tooling in Rust wherever practical.
- If a proposed change could reduce the ratio, calculate the projected ratio before applying it. If below 80%, do not make that change; redesign it in Rust.
- Never weaken, bypass, remove, or change the meaning of the ratio checker or CI enforcement.
- Documentation and Markdown do not count as implementation source under the current checker.

## 4. Architecture and compatibility
- Preserve both independent kernel tracks: x86_64 (kernel/) and i686 (kernel32/).
- Do not merge the architecture-specific kernels or silently drop i686 support.
- Preserve existing BIOS boot paths, boot-information ABI, kernel entry contracts, linker layouts, and build pipelines.
- UEFI applications currently provide a boot screen; do not claim UEFI kernel handoff exists until implemented and tested.
- Keep no_std and freestanding constraints in kernel code. Avoid host-only APIs, implicit allocation, and unsupported runtime assumptions.
- Respect workspace crate boundaries: boot-core, process-abi, app-model, vfs, bootloader and kernel crates.

## 5. Engineering approach
- Inspect relevant implementation, callers, interrupt paths, build scripts, CI workflows, documentation and tests before editing.
- Extend existing working code rather than replacing it without a demonstrated technical reason.
- Make incremental, reviewable changes. Avoid unrelated refactors and broad formatting churn.
- Keep hardware access and unsafe Rust narrowly scoped. Document safety invariants and use explicit unsafe blocks as required by crate lints.
- Validate hardware status, timeouts, packet framing, bounds, overflow, concurrency and interrupt acknowledgement.
- Interrupt handlers must remain bounded and must not perform blocking work, allocate, or call complex desktop/application code. Queue events for normal kernel context.
- Distinguish implemented, build-tested, QEMU-tested and real-hardware-tested status.

## 6. Testing and validation
- Run relevant formatting, tests and architecture builds where the environment permits.
- Preserve and extend GitHub Actions checks. Do not remove tests or loosen acceptance criteria to hide regressions.
- Validate x86_64 and i686 independently when shared or architecture-sensitive subsystems change.
- For input/device work, test protocol parsing and edge cases, initialization failure paths, interrupt routing and runtime behavior where feasible.
- Check the final diff for accidental files, generated output, secrets, unrelated edits and non-Rust source growth.
- If a test cannot be run, say so plainly. Never report an unrun test as passing.
- Update PLAN.md, README.md or relevant docs/ files when project status or architecture behavior changes. Only check off milestones after required validation succeeds.

## 7. Mouse and input direction
- Build on existing PS/2 keyboard and mouse code and legacy PIC/IDT setup.
- Keep IRQ handlers small: read device data, update bounded state or enqueue events, and acknowledge the correct PIC(s).
- Decode PS/2 packets defensively, including synchronization, signed deltas, overflow and button transitions.
- Keep pointer coordinates within active display bounds.
- Deliver click/button events to desktop code outside interrupt context.
- Preserve keyboard-only operation and diagnostic shell access as recovery paths.
- Do not claim full desktop interaction, application launching, focus, windows, wheel support or i686 parity until each is implemented and validated.

## 8. Documentation and communication
- Treat this file as the persistent source of contributor instructions. Future AI sessions must read it first and follow it without asking the owner to repeat the rules.
- Keep documentation factual and aligned with code. Clearly label planned, partial, implemented and validated functionality.
- In handoff notes, report changed files, behavior, tests actually run, test failures/limitations, Rust percentage and resulting commit SHA.

## 9. Final pre-push checklist
1. Confirm target is main and inspect its latest head.
2. Confirm no files or code came from another repository.
3. Review the full diff.
4. Run the Rust percentage checker; require at least 80.00% and preserve the high Rust share.
5. Run relevant tests/builds and report any that could not be run.
6. Confirm BIOS and both architecture tracks remain intact.
7. Commit and push directly to main without force-pushing.
8. Report exact commit and validation results.

If a requested change conflicts with these rules, stop and choose a compliant implementation. Do not silently relax a rule.