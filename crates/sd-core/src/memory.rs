//! How much memory the machine has, for choosing models that fit.

/// The machine's memory, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    /// What programs can still take without others being pushed out to disk. `None` where the
    /// system gives no such number (macOS).
    pub available: Option<u64>,
}

/// Reads the memory of this machine; `None` if the system does not say.
pub fn read() -> Option<Memory> {
    platform::read()
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    pub fn read() -> Option<super::Memory> {
        let mut s = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: `s` is a valid structure whose length field is set, as the call requires.
        let ok = unsafe { GlobalMemoryStatusEx(&mut s) };
        (ok != 0).then_some(super::Memory {
            total: s.ullTotalPhys,
            available: Some(s.ullAvailPhys),
        })
    }
}

#[cfg(target_os = "linux")]
mod platform {
    pub fn read() -> Option<super::Memory> {
        super::parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    pub fn read() -> Option<super::Memory> {
        let mut total = 0u64;
        let mut len = size_of::<u64>();
        // SAFETY: the name is NUL-terminated, and `len` is the size of the buffer `total`.
        let r = unsafe {
            libc::sysctlbyname(
                c"hw.memsize".as_ptr(),
                (&raw mut total).cast(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        (r == 0 && len == size_of::<u64>()).then_some(super::Memory {
            total,
            available: None,
        })
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod platform {
    pub fn read() -> Option<super::Memory> {
        None
    }
}

/// The two lines needed of Linux's `/proc/meminfo` ("MemTotal:  16316412 kB").
#[cfg(any(target_os = "linux", test))]
fn parse_meminfo(text: &str) -> Option<Memory> {
    let field = |name: &str| -> Option<u64> {
        let line = text.lines().find_map(|l| l.strip_prefix(name))?;
        let kib: u64 = line.split_whitespace().next()?.parse().ok()?;
        Some(kib * 1024)
    };
    Some(Memory {
        total: field("MemTotal:")?,
        available: field("MemAvailable:"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo_is_read_in_bytes() {
        let m = parse_meminfo(
            "MemTotal:       16316412 kB\nMemFree:          812340 kB\nMemAvailable:    9000000 kB\n",
        )
        .unwrap();
        assert_eq!(m.total, 16_316_412 * 1024);
        assert_eq!(m.available, Some(9_000_000 * 1024));
        assert_eq!(parse_meminfo("MemFree: 1 kB\n"), None);
    }

    #[test]
    fn this_machine_has_memory() {
        let m = read().expect("the systems SonicDiar runs on all say");
        assert!(m.total > 256 << 20, "{m:?}");
        assert!(m.available.is_none_or(|a| a <= m.total), "{m:?}");
    }
}
