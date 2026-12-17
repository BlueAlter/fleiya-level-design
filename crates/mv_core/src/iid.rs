//! LDtk-style instance identifiers (IIDs).
//!
//! An IID is a UUID-v1-shaped lowercase string (`8-4-4-4-12`) attached to
//! instances that can be referenced or duplicated: project, world, level,
//! layer instance and entity instance. Definitions keep their integer ids.
//!
//! Generation is pure and deterministic: it depends only on the project seed
//! and a monotonic counter, never on the system clock or filesystem, so tests
//! and the golden fixture are reproducible and `mv_core` stays fs-free.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Stable string identifier for a project instance (UUID-v1-shaped).
///
/// The empty string means "unset"; [`Iid::nil`] creates it. Serialized
/// transparently as a plain JSON string.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Iid(String);

impl Iid {
    /// Creates an IID from an existing string without validating it.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns an empty, unset IID.
    pub fn nil() -> Self {
        Self(String::new())
    }

    /// Returns the IID as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` when no IID has been assigned yet.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns `true` for the canonical 36-character UUID shape emitted by
    /// [`Iid::from_seed`]: hyphens at 8/13/18/23 and lowercase hex elsewhere.
    pub fn is_valid(&self) -> bool {
        let bytes = self.0.as_bytes();
        if bytes.len() != 36 {
            return false;
        }
        for (idx, byte) in bytes.iter().enumerate() {
            let is_hyphen_pos = matches!(idx, 8 | 13 | 18 | 23);
            if is_hyphen_pos {
                if *byte != b'-' {
                    return false;
                }
            } else if !byte.is_ascii_digit() && !(b'a'..=b'f').contains(byte) {
                return false;
            }
        }
        true
    }

    /// Returns the RFC 4122 version nibble (the first nibble of the 3rd group).
    pub fn version_nibble(&self) -> Option<u8> {
        let byte = self.0.as_bytes().get(14)?;
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        }
    }

    /// Returns the RFC 4122 variant nibble (the first nibble of the 4th group).
    pub fn variant_nibble(&self) -> Option<u8> {
        let byte = self.0.as_bytes().get(19)?;
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        }
    }

    /// Deterministically derives a UUID-v1-shaped IID from `(seed, n)`.
    ///
    /// The layout mirrors a version-1 UUID: timestamp fields, clock sequence
    /// with the RFC 4122 variant bits, and a 48-bit node with the multicast
    /// bit set. The timestamp is a synthetic epoch base plus `n` so changing
    /// the counter always changes the timestamp field.
    pub fn from_seed(seed: u64, n: u64) -> Self {
        let ts = 0x01E0_0000_0000_0000u64.wrapping_add(n);
        let time_low = (ts & 0xFFFF_FFFF) as u32;
        let time_mid = ((ts >> 32) & 0xFFFF) as u16;
        let time_hi = (((ts >> 48) & 0x0FFF) as u16) | 0x1000;

        let clock_seq = (splitmix64(seed ^ n) & 0x3FFF) as u16;
        let seq_hi = ((clock_seq >> 8) as u8) | 0x80;
        let seq_lo = (clock_seq & 0xFF) as u8;

        let node = (splitmix64(seed) & 0x0000_FFFF_FFFF_FFFF) | 0x0000_0100_0000_0000;

        Self(format!(
            "{time_low:08x}-{time_mid:04x}-{time_hi:04x}-{seq_hi:02x}{seq_lo:02x}-{node:012x}"
        ))
    }
}

impl fmt::Display for Iid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for Iid {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Standard splitmix64 finalizer used to derive clock sequence and node bits.
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Allocates the next IID from `seed` and `next`, skipping any value already
/// present in `used`. Advances `next` so the counter is never reused.
pub(crate) fn allocate_from_seed(seed: u64, next: &mut Option<u64>, used: &[Iid]) -> Iid {
    let mut n = next.unwrap_or(0);
    loop {
        let candidate = Iid::from_seed(seed, n);
        n = n.saturating_add(1);
        if !used.contains(&candidate) {
            *next = Some(n);
            return candidate;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn iid_shape_is_uuid_v1() {
        let iid = Iid::from_seed(0, 0);
        let s = iid.as_str();
        assert_eq!(s.len(), 36);
        assert!(iid.is_valid());
        let bytes = s.as_bytes();
        assert_eq!(bytes.get(8), Some(&b'-'));
        assert_eq!(bytes.get(13), Some(&b'-'));
        assert_eq!(bytes.get(18), Some(&b'-'));
        assert_eq!(bytes.get(23), Some(&b'-'));
        assert_eq!(iid.version_nibble(), Some(1));
        assert!(matches!(iid.variant_nibble(), Some(v) if (0x8..=0xb).contains(&v)));
        assert!(bytes.iter().all(|b| *b == b'-' || b.is_ascii_hexdigit()));
        assert_eq!(s, s.to_lowercase());
    }

    #[test]
    fn iid_is_deterministic_per_seed_and_counter() {
        assert_eq!(Iid::from_seed(0, 7), Iid::from_seed(0, 7));
        assert_ne!(Iid::from_seed(0, 7), Iid::from_seed(0, 8));
        assert_ne!(Iid::from_seed(0, 7), Iid::from_seed(1, 7));
        // The default project seed must produce a stable known value.
        assert_eq!(
            Iid::from_seed(0, 0).as_str(),
            "00000000-0000-11e0-8daf-a9397b1dcdaf"
        );
    }

    #[test]
    fn iid_allocations_are_unique() {
        let mut set = BTreeSet::new();
        let mut next = None;
        for _ in 0..10_000 {
            let iid = allocate_from_seed(0, &mut next, &[]);
            assert!(iid.is_valid());
            assert!(set.insert(iid), "duplicate IID generated");
        }
        assert_eq!(next, Some(10_000));
    }

    #[test]
    fn nil_and_invalid_iids() {
        assert!(Iid::nil().is_empty());
        assert_eq!(Iid::default(), Iid::nil());
        assert!(!Iid::nil().is_valid());
        assert!(!Iid::new("not-a-uuid").is_valid());
        assert!(!Iid::new("e0000000-0000-1000-9b6d-5f2b3f37a5a").is_valid());
        assert_eq!(Iid::new("x").version_nibble(), None);
        assert_eq!(Iid::new("x").variant_nibble(), None);
    }

    #[test]
    fn serde_is_transparent_string() {
        let iid = Iid::from_seed(3, 4);
        let encoded = ron::to_string(&iid).unwrap_or_default();
        assert_eq!(encoded, format!("\"{iid}\""));
        let back: Iid = match ron::from_str(&encoded) {
            Ok(v) => v,
            Err(_) => Iid::new("parse-failed"),
        };
        assert_eq!(back, iid);
        // An unset IID survives a round trip as the empty string.
        let empty: Iid = match ron::from_str("\"\"") {
            Ok(v) => v,
            Err(_) => Iid::new("parse-failed"),
        };
        assert_eq!(empty, Iid::nil());
    }
}
