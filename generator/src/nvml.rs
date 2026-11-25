//! NVIDIA's management library (NVML), which every NVIDIA driver installs
//! (`nvml.dll` in System32 on Windows, `libnvidia-ml.so.1` on Linux):
//! whether this computer has an NVIDIA card and how much memory it has
//! free, asked before any CUDA DLL is loaded, so that the CUDA set is
//! loaded only where it can run (see `device`). Also the card's memory in
//! use, for measuring a picture's peak.
//!
//! Declarations by hand from `nvml.h` (the three calls used); NVML's ABI is
//! versioned by these `_v2` names and has been stable since 2016.

use libloading::Library;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};

#[repr(C)]
#[derive(Default)]
struct Memory {
    total: u64,
    free: u64,
    used: u64,
}

/// An NVIDIA card as NVML sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub free: u64,
    pub total: u64,
}

pub struct Nvml {
    count: unsafe extern "C" fn(*mut c_uint) -> c_int,
    handle: unsafe extern "C" fn(c_uint, *mut *mut c_void) -> c_int,
    memory: unsafe extern "C" fn(*mut c_void, *mut Memory) -> c_int,
    name: unsafe extern "C" fn(*mut c_void, *mut c_char, c_uint) -> c_int,
    _library: Library,
}

impl Nvml {
    /// NVML, if this computer has an NVIDIA driver.
    pub fn open() -> Option<Nvml> {
        // (by its full path in System32, never by a search: see `probe::system_library`)
        let file = crate::probe::system_library("nvml.dll", "libnvidia-ml.so.1");
        // SAFETY: the driver's own library; its initialiser has no preconditions
        let library = unsafe { Library::new(file) }.ok()?;
        // SAFETY: the types are those of nvml.h
        unsafe {
            let init: unsafe extern "C" fn() -> c_int = *library.get(b"nvmlInit_v2\0").ok()?;
            if init() != 0 {
                return None;
            }
            Some(Nvml {
                count: *library.get(b"nvmlDeviceGetCount_v2\0").ok()?,
                handle: *library.get(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?,
                memory: *library.get(b"nvmlDeviceGetMemoryInfo\0").ok()?,
                name: *library.get(b"nvmlDeviceGetName\0").ok()?,
                _library: library,
            })
        }
    }

    /// The NVIDIA cards, with their memory now.
    pub fn cards(&self) -> Vec<Card> {
        let mut n: c_uint = 0;
        // SAFETY: out-pointers to locals; a name buffer of the size given
        unsafe {
            if (self.count)(&mut n) != 0 {
                return Vec::new();
            }
            (0..n)
                .filter_map(|i| {
                    let mut h = std::ptr::null_mut();
                    if (self.handle)(i, &mut h) != 0 {
                        return None;
                    }
                    let mut m = Memory::default();
                    if (self.memory)(h, &mut m) != 0 {
                        return None;
                    }
                    let mut buf = [0 as c_char; 96];
                    let name = if (self.name)(h, buf.as_mut_ptr(), buf.len() as c_uint) == 0 { CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned() } else { "an NVIDIA card".into() };
                    Some(Card { name, free: m.free, total: m.total })
                })
                .collect()
        }
    }

    /// Memory in use on card `index`, in bytes, by every program.
    pub fn used(&self, index: u32) -> Option<u64> {
        let mut h = std::ptr::null_mut();
        let mut m = Memory::default();
        // SAFETY: as `cards`
        unsafe { ((self.handle)(index, &mut h) == 0 && (self.memory)(h, &mut m) == 0).then_some(m.used) }
    }
}
