#![no_std]
//! Shared, architecture-neutral process and syscall ABI definitions.
//!
//! Register capture and privilege transitions remain architecture-specific;
//! syscall numbers, error values and pointer-range rules are shared.

pub const SYSCALL_VECTOR: u8 = 0x80;
pub const SYSCALL_ABI_VERSION: u16 = 1;
pub const MAX_SYSCALL_BUFFER: usize = 4096;
pub const USER_ADDRESS_MIN: u64 = 0x1_0000;
pub const X86_64_USER_ADDRESS_END: u64 = 0x0000_8000_0000_0000;
pub const I686_USER_ADDRESS_END: u64 = 0xC000_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum Syscall {
    Exit = 0,
    Write = 1,
    Yield = 2,
    GetPid = 3,
    SleepTicks = 4,
}

impl Syscall {
    pub const fn decode(number: usize) -> Option<Self> {
        match number {
            0 => Some(Self::Exit),
            1 => Some(Self::Write),
            2 => Some(Self::Yield),
            3 => Some(Self::GetPid),
            4 => Some(Self::SleepTicks),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(isize)]
pub enum Error {
    Permission = -1,
    BadFileDescriptor = -9,
    NoMemory = -12,
    Fault = -14,
    InvalidArgument = -22,
    NotImplemented = -38,
}

impl Error {
    pub const fn code(self) -> isize { self as isize }
}

/// Normalized syscall arguments after the architecture-specific trap frame
/// has been captured. Only the arguments required by a call are consumed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Arguments {
    pub values: [usize; 6],
}

impl Arguments {
    pub const fn new(values: [usize; 6]) -> Self { Self { values } }
    pub const fn get(&self, index: usize) -> Option<usize> {
        if index < self.values.len() { Some(self.values[index]) } else { None }
    }
}

/// Check a half-open user range without allowing integer overflow.
///
/// Empty ranges are accepted only when their start is itself inside the user
/// address interval. The upper bound is exclusive.
pub const fn user_range_valid(
    start: u64,
    length: u64,
    lower_inclusive: u64,
    upper_exclusive: u64,
) -> bool {
    if lower_inclusive >= upper_exclusive || start < lower_inclusive || start >= upper_exclusive {
        return false;
    }
    match start.checked_add(length) {
        Some(end) => end <= upper_exclusive,
        None => false,
    }
}

pub const fn x86_64_user_range_valid(start: u64, length: u64) -> bool {
    user_range_valid(start, length, USER_ADDRESS_MIN, X86_64_USER_ADDRESS_END)
}

pub const fn i686_user_range_valid(start: u32, length: u32) -> bool {
    user_range_valid(start as u64, length as u64, USER_ADDRESS_MIN, I686_USER_ADDRESS_END)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syscall_numbers_are_stable() {
        assert_eq!(Syscall::decode(0), Some(Syscall::Exit));
        assert_eq!(Syscall::decode(4), Some(Syscall::SleepTicks));
        assert_eq!(Syscall::decode(5), None);
    }

    #[test]
    fn user_ranges_reject_kernel_and_wrapped_memory() {
        assert!(x86_64_user_range_valid(0x1_0000, 16));
        assert!(!x86_64_user_range_valid(0x8000, 16));
        assert!(!x86_64_user_range_valid(0x0000_7fff_ffff_fff0, 32));
        assert!(i686_user_range_valid(0x10_0000, 4096));
        assert!(!i686_user_range_valid(0xC000_0000, 1));
        assert!(!i686_user_range_valid(u32::MAX - 4, 16));
    }
}
