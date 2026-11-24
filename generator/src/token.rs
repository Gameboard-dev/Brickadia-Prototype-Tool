//! Random names for jobs and the token the editor must show: from the
//! system's own random source (BCryptGenRandom on Windows,
//! `/dev/urandom` elsewhere), not a crate.

/// `n` random bytes as `2n` lowercase hexadecimal digits.
pub fn hex(n: usize) -> String {
    let mut bytes = vec![0u8; n];
    fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(windows)]
fn fill(buf: &mut [u8]) {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(algorithm: *mut std::ffi::c_void, buffer: *mut u8, size: u32, flags: u32) -> i32;
    }
    /// BCRYPT_USE_SYSTEM_PREFERRED_RNG: no algorithm handle needed
    const SYSTEM_RNG: u32 = 2;
    // SAFETY: a buffer of the length given
    let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32, SYSTEM_RNG) };
    assert_eq!(status, 0, "the system's random source failed (status {status:#x})");
}

#[cfg(not(windows))]
fn fill(buf: &mut [u8]) {
    use std::io::Read;
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(buf)).expect("the system's random source, /dev/urandom");
}

/// Whether `t` is a token as the editor reads one: 16 to 128 letters and digits.
pub fn valid(t: &str) -> bool {
    (16..=128).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_are_random_hexadecimal_of_the_length_asked() {
        let (a, b) = (super::hex(16), super::hex(16));
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
        assert!(super::valid(&a));
    }
}
