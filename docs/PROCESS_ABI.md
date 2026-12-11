# RUST-OS process and system-call architecture

**Status:** architecture specification with the initial shared ABI crate implemented; no user-mode execution is claimed yet.

The initial architecture-neutral definitions now live in the no_std workspace crate
`process-abi` and are linked by both kernel targets. It defines syscall numbers,
error values, normalized argument storage, user-address bounds and overflow-safe
range checks. Host-side unit tests cover syscall-number stability and invalid
user ranges; CI runs these tests in both architecture workflows.

This document defines the first large Phase 3 foundation. It is intentionally
architecture-first: the process model and kernel boundary are designed before
every device driver and desktop feature is complete. Storage and filesystem
work can proceed alongside it and will become the persistent executable source.

## Goals

- Run native RUST-OS programs outside ring 0.
- Keep the kernel and each process in separate address-space protection domains.
- Provide a small, versioned system-call ABI shared semantically by x86_64 and
  i686, with architecture-specific register conventions.
- Support deterministic process creation, scheduling, termination and cleanup.
- Keep the kernel Rust-first and retain separate x86_64 and i686 implementations.

## Non-goals for the first milestone

- POSIX compatibility.
- Running arbitrary Windows PE executables.
- Dynamic linking, shared libraries or a complex userspace runtime.
- A graphical shell or package manager before the process boundary is proven.

## Execution model

A process owns an address space, one or more threads in later milestones,
a kernel-maintained identity, a privilege level, and a lifecycle state.

Initial lifecycle states:

- `New`: allocated but not runnable.
- `Ready`: eligible for CPU time.
- `Running`: currently executing.
- `Blocked`: waiting for a kernel event or timer.
- `Exited(code)`: terminated; resources are reclaimed after it is no longer
  referenced by the scheduler.

The first scheduler should be single-CPU round-robin. It must save and restore
all architecturally required integer registers, instruction pointer, flags,
stack pointer and address-space root. Floating-point/SIMD state must either be
saved/restored or disabled for user processes until that support exists.
Kernel code must never trust user-provided register values or pointers.

## Privilege and address-space requirements

### Common requirements

- User pages are present only in the owning process address space and carry
  user-accessible permissions at every paging level.
- Kernel text, kernel data, interrupt stacks, page tables and device mappings
  remain supervisor-only.
- A user process cannot map physical memory, edit page tables, change control
  registers, or access port I/O.
- Validate canonical/range/alignment/overflow conditions before mapping.
- Validate and safely copy user pointers before a syscall reads or writes them.
- On process exit, release owned user frames, page tables, handles and kernel
  stacks exactly once.
- An invalid user access terminates the process; it must not panic the kernel.

### x86_64

The existing four-level page-table manager has a USER leaf flag, but process
support also requires propagating USER permission through every parent entry
for user mappings. A process root must retain supervisor-only kernel mappings
while isolating its user mappings. Kernel entry must use a trusted per-thread
kernel stack and a valid TSS privilege-transition stack. The transition path
must not expose kernel addresses or return to user mode with unsafe flags.

### i686

The current non-PAE page-table manager has a USER PTE flag, but PDE permissions
must also be set for user mappings. Each process needs a page-directory root
that preserves the required supervisor-only kernel mappings. Add and validate
a 32-bit TSS with a kernel stack for ring transitions before enabling ring 3.
The initial design is limited to the currently supported physical-memory
window; PAE and memory above that window are separate future work.

The two architectures share syscall meanings and process semantics, not page
table structures or interrupt-frame layouts.

## System-call ABI v1

Use a dedicated software interrupt gate at vector `0x80` with DPL 3 on both
architectures for the first implementation. This is deliberately simpler to
audit than introducing separate fast-syscall mechanisms on the two targets.
The gate must enter a trusted kernel stack before dispatch.

Syscall numbers are stable across architectures:

| Number | Name | Arguments | Result |
| ---: | --- | --- | --- |
| 0 | `exit` | exit code | Does not return |
| 1 | `write` | fd, user pointer, byte length | bytes written or negative error |
| 2 | `yield` | none | 0 or negative error |
| 3 | `getpid` | none | process identifier |
| 4 | `sleep_ticks` | tick count | 0 or negative error |

Register convention:

- x86_64: syscall number in `rax`; arguments in `rdi, rsi, rdx, r10, r8, r9`;
  result in `rax`.
- i686: syscall number in `eax`; arguments in `ebx, ecx, edx, esi, edi, ebp`;
  result in `eax`.

The first implementation needs only the arguments actually used by each call.
Unused argument registers are reserved for ABI growth. Negative results are
small stable error codes; their names and values must be defined in one shared
Rust ABI module before the first userspace program is built.

For `write`, the initial implementation supports stdout/stderr only, caps one
request at 4096 bytes, validates the entire user range, and copies through a
bounded kernel buffer before touching the console or serial device. It must
never dereference an unvalidated user pointer in privileged code.

## Executable loading

Start with a deliberately small native ELF subset for each architecture:

- Validate ELF magic, class, endianness, machine, version and program-header bounds.
- Accept only loadable segments with valid sizes, alignment and non-overlapping
  user virtual ranges.
- Reject segments that overlap kernel space, wrap address arithmetic, or request
  writable-and-executable memory.
- Map zero-filled memory for the segment's memory size and copy only its file
  size.
- Require the entry point to land in an executable user mapping.
- Build a bounded initial user stack with a documented alignment.
- Reject unsupported relocations and dynamic linking rather than guessing.

Initially load a tiny built-in test program from a kernel-embedded byte array.
Once the block-device and filesystem layers are ready, add loading from files
without changing the process or syscall ABI.

## Implementation milestones and acceptance

1. **ABI and invariants:** add shared syscall numbers/error definitions and
   unit-style validation tests for address ranges, ELF headers and segment
   bounds. No ring-3 entry yet.
2. **Privilege transition:** add user descriptors/TSS support and a DPL-3
   syscall gate on each architecture. QEMU test a controlled ring-3 entry and
   return with kernel mappings still supervisor-only.
3. **Address spaces:** create/destroy process roots; test user/supervisor
   permissions, cross-process isolation, invalid pointers and frame reclamation.
4. **Syscalls:** implement `exit`, bounded `write`, `yield`, `getpid` and
   `sleep_ticks`; test invalid numbers, invalid pointers and return values.
5. **Loader and scheduler:** load the embedded test ELF, schedule it, observe
   output through `write`, and verify process exit reclaims resources.
6. **Persistence integration:** load the same executable from the filesystem
   after the block and filesystem milestones are complete.

Every milestone must build and run independently on x86_64 and i686. A feature
is not complete merely because one architecture compiles. Preserve BIOS boot
and the existing shell/QEMU tests throughout.

## Security review checklist

- No user-accessible parent page-table entries unless needed for a user mapping.
- No user mapping of kernel, MMIO, page-table or interrupt-stack memory.
- No unbounded user copy, integer overflow or unchecked pointer arithmetic.
- No returning to ring 3 with interrupts or segment state in an unsafe condition.
- No kernel panic for a recoverable user-process fault.
- No double-free during process exit, failed load or partial address-space setup.
- Tests cover both valid and deliberately malformed executable images.
