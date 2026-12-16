//! The two things the hub reads from a picture's EXIF block: which way up it goes (tag 0x0112)
//! and the day it was taken (0x9003 DateTimeOriginal in the EXIF directory, else 0x0132
//! DateTime). Anything else in the block is skipped; anything malformed reads as nothing.

/// What the block says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exif {
    /// 1 (upright) to 8; 1 when the block does not say.
    pub orientation: u8,
    /// `YYYY-MM-DD`.
    pub taken: Option<String>,
}

/// Read a TIFF-structured EXIF block, with or without the `Exif\0\0` header in front.
pub fn read(block: &[u8]) -> Exif {
    let t = block.strip_prefix(b"Exif\0\0").unwrap_or(block);
    let mut out = Exif {
        orientation: 1,
        taken: None,
    };
    let Some(le) = (match t.get(..4) {
        Some([b'I', b'I', 42, 0]) => Some(true),
        Some([b'M', b'M', 0, 42]) => Some(false),
        _ => None,
    }) else {
        return out;
    };
    let u16_at = |o: usize| -> Option<u16> {
        let b = t.get(o..o + 2)?;
        Some(if le {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32_at = |o: usize| -> Option<u32> {
        let b = t.get(o..o + 4)?;
        Some(if le {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        })
    };
    // Each entry: tag, type, count, value or offset.
    let entries = |ifd: usize| -> Vec<(u16, u16, u32, usize)> {
        let Some(n) = u16_at(ifd) else {
            return Vec::new();
        };
        (0..n.min(512) as usize)
            .filter_map(|i| {
                let e = ifd + 2 + i * 12;
                Some((u16_at(e)?, u16_at(e + 2)?, u32_at(e + 4)?, e + 8))
            })
            .collect()
    };
    let ascii = |ty: u16, count: u32, at: usize| -> Option<String> {
        if ty != 2 || count < 10 {
            return None;
        }
        let off = u32_at(at)? as usize;
        let s = t.get(off..off + 10)?;
        let s = std::str::from_utf8(s).ok()?;
        // "2024:05:12 13:45:00": the date part, with dashes.
        let d = s.replace(':', "-");
        let ok = d.len() == 10
            && d.bytes().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
            && !d.starts_with("0000");
        ok.then_some(d)
    };
    let Some(ifd0) = u32_at(4).map(|o| o as usize) else {
        return out;
    };
    let mut fallback = None;
    for (tag, ty, count, at) in entries(ifd0) {
        match tag {
            0x0112 if ty == 3 && count >= 1 => {
                let v = u16_at(at).unwrap_or(1);
                if (1..=8).contains(&v) {
                    out.orientation = v as u8;
                }
            }
            0x0132 => fallback = ascii(ty, count, at),
            0x8769 => {
                if let Some(sub) = u32_at(at) {
                    for (tag, ty, count, at) in entries(sub as usize) {
                        if tag == 0x9003 {
                            out.taken = ascii(ty, count, at);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if out.taken.is_none() {
        out.taken = fallback;
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A little-endian EXIF block with an orientation and a DateTimeOriginal (tests build JPEGs
    /// with it).
    pub(crate) fn block(orientation: u16, taken: Option<&str>) -> Vec<u8> {
        let mut t: Vec<u8> = b"Exif\0\0II\x2a\0\x08\0\0\0".to_vec();
        let base = 6;
        // IFD0 at 8: two entries (orientation, EXIF pointer), next IFD 0.
        let ifd0 = 8;
        let sub = ifd0 + 2 + 2 * 12 + 4;
        let date_at = sub + 2 + 12 + 4;
        t.extend_from_slice(&2u16.to_le_bytes());
        t.extend_from_slice(&0x0112u16.to_le_bytes());
        t.extend_from_slice(&3u16.to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&(orientation as u32).to_le_bytes());
        t.extend_from_slice(&0x8769u16.to_le_bytes());
        t.extend_from_slice(&4u16.to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&(sub as u32).to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(t.len() - base, sub);
        let entries = u16::from(taken.is_some());
        t.extend_from_slice(&entries.to_le_bytes());
        if taken.is_some() {
            t.extend_from_slice(&0x9003u16.to_le_bytes());
            t.extend_from_slice(&2u16.to_le_bytes());
            t.extend_from_slice(&20u32.to_le_bytes());
            t.extend_from_slice(&(date_at as u32).to_le_bytes());
        }
        t.extend_from_slice(&0u32.to_le_bytes());
        if let Some(d) = taken {
            while t.len() - base < date_at {
                t.push(0);
            }
            t.extend_from_slice(d.as_bytes());
            t.push(0);
        }
        t
    }

    #[test]
    fn reads_the_turn_and_the_day_taken() {
        let e = read(&block(6, Some("2024:05:12 13:45:00")));
        assert_eq!(e.orientation, 6);
        assert_eq!(e.taken.as_deref(), Some("2024-05-12"));
        assert_eq!(
            read(&block(1, None)),
            Exif {
                orientation: 1,
                taken: None
            }
        );
    }

    #[test]
    fn nonsense_reads_as_nothing() {
        for junk in [
            &b""[..],
            b"Exif\0\0",
            b"MM\0\x2a\xff\xff\xff\xff",
            &[0u8; 64],
        ] {
            assert_eq!(
                read(junk),
                Exif {
                    orientation: 1,
                    taken: None
                }
            );
        }
        assert_eq!(read(&block(9, Some("0000:00:00 00:00:00"))).orientation, 1);
        assert_eq!(read(&block(3, Some("0000:00:00 00:00:00"))).taken, None);
    }
}
