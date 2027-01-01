//! The computer or phone the on-device models run on (`jf_core::Config::computer`). The core reads
//! a Linux or Android device's memory itself; macOS and Windows are asked here, as that takes a
//! call into the system.

use jf_core::Device;

/// This device, with its memory where the system says it.
pub(crate) fn computer() -> Device {
    let this = Device::this();
    Device {
        memory_bytes: memory().or(this.memory_bytes),
        ..this
    }
}

/// The memory of a Mac, in bytes.
#[cfg(target_vendor = "apple")]
fn memory() -> Option<u64> {
    use std::ffi::{c_char, c_int, c_void};

    unsafe extern "C" {
        /// `sysctl(3)`, in the system library every program links.
        fn sysctlbyname(
            name: *const c_char,
            old: *mut c_void,
            old_length: *mut usize,
            new: *mut c_void,
            new_length: usize,
        ) -> c_int;
    }

    let mut bytes = 0_u64;
    let mut length = size_of::<u64>();
    // SAFETY: the name ends with a zero byte; `bytes` and `length` live through the call and say
    // how much may be written, which for `hw.memsize` is one 64-bit number; nothing is set.
    let code = unsafe {
        sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut bytes).cast(),
            &raw mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    (code == 0 && length == size_of::<u64>() && bytes > 0).then_some(bytes)
}

/// The memory of a Windows computer, in bytes.
#[cfg(windows)]
fn memory() -> Option<u64> {
    /// `MEMORYSTATUSEX` (sysinfoapi.h).
    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatus {
        length: u32,
        load: u32,
        total: u64,
        available: u64,
        total_page_file: u64,
        available_page_file: u64,
        total_virtual: u64,
        available_virtual: u64,
        available_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
    }

    let mut status = MemoryStatus {
        length: size_of::<MemoryStatus>() as u32,
        ..MemoryStatus::default()
    };
    // SAFETY: `status` is laid out as the system's structure, says its own size, and lives
    // through the call.
    let filled = unsafe { GlobalMemoryStatusEx(&raw mut status) } != 0;
    (filled && status.total > 0).then_some(status.total)
}

#[cfg(not(any(target_vendor = "apple", windows)))]
fn memory() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_memory_is_known_on_every_platform() {
        let device = super::computer();
        // From a small virtual machine to the largest workstation.
        let plausible = (1_u64 << 28)..(1_u64 << 46);
        assert!(
            device
                .memory_bytes
                .is_some_and(|bytes| plausible.contains(&bytes)),
            "{device:?}"
        );
        assert!(device.cores >= 1);
    }
}
