//! A baseline JPEG encoder for the hub's prepared photos (decision D43): 8-bit YCbCr with the
//! colour halved each way (4:2:0), the example tables of ITU-T T.81 Annex K, one quality. Small
//! enough to read in one sitting, and no licence beyond the project's own.

/// The order coefficients are written in: `ZIGZAG[i]` is the i-th one's place in the block.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// T.81 Annex K.1, in the block's own order: luminance, then chrominance.
const LUMA_Q: [u16; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];
const CHROMA_Q: [u16; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

/// T.81 Annex K.3: code lengths (how many codes of 1 to 16 bits) and the symbols, in order.
const DC_LUMA_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const DC_CHROMA_BITS: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
const DC_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const AC_LUMA_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d];
const AC_LUMA_VALS: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
    0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0,
    0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28,
    0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
    0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5,
    0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];
const AC_CHROMA_BITS: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77];
const AC_CHROMA_VALS: [u8; 162] = [
    0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71,
    0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0,
    0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26,
    0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
    0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5,
    0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
    0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda,
    0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

/// The quality the hub writes at: sharp on a screen across a room, about 0.2 to 0.4 bytes a pixel.
pub const QUALITY: u8 = 85;

/// A table scaled for `quality` (1 to 100), the usual way: 50 is the table itself.
fn scaled(base: &[u16; 64], quality: u8) -> [u16; 64] {
    let q = quality.clamp(1, 100) as u32;
    let s = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let mut out = [0u16; 64];
    for (o, b) in out.iter_mut().zip(base) {
        *o = ((*b as u32 * s + 50) / 100).clamp(1, 255) as u16;
    }
    out
}

/// A canonical Huffman code for every symbol: `(code, length)`.
fn codes(bits: &[u8; 16], vals: &[u8]) -> [(u16, u8); 256] {
    let mut out = [(0u16, 0u8); 256];
    let (mut code, mut k) = (0u16, 0usize);
    for (len, n) in bits.iter().enumerate() {
        for _ in 0..*n {
            out[vals[k] as usize] = (code, len as u8 + 1);
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    out
}

struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn put(&mut self, code: u32, len: u8) {
        if len == 0 {
            return;
        }
        self.acc = (self.acc << len) | (code & ((1u32 << len) - 1));
        self.n += len as u32;
        while self.n >= 8 {
            let b = (self.acc >> (self.n - 8)) as u8;
            self.out.push(b);
            // A 0xFF in the data is followed by a zero, so it is never read as a marker.
            if b == 0xFF {
                self.out.push(0);
            }
            self.n -= 8;
            self.acc &= (1u32 << self.n) - 1;
        }
    }

    fn flush(&mut self) {
        if self.n > 0 {
            let pad = 8 - self.n as u8;
            self.put((1u32 << pad) - 1, pad);
        }
    }
}

/// How many bits `v` takes, and the bits themselves (negative values one's-complemented).
fn magnitude(v: i32) -> (u8, u32) {
    let a = v.unsigned_abs();
    let size = (32 - a.leading_zeros()) as u8;
    let bits = if v < 0 {
        (v - 1) as u32 & ((1u32 << size) - 1)
    } else {
        v as u32
    };
    (size, bits)
}

/// `COS[u][x]` = C(u)/2 cos((2x+1)uπ/16), the forward DCT's basis.
fn cos_table() -> [[f32; 8]; 8] {
    let mut t = [[0f32; 8]; 8];
    for (u, row) in t.iter_mut().enumerate() {
        let c = if u == 0 {
            std::f32::consts::FRAC_1_SQRT_2
        } else {
            1.0
        };
        for (x, v) in row.iter_mut().enumerate() {
            *v = c / 2.0 * (((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI) / 16.0).cos();
        }
    }
    t
}

struct Encoder {
    bits: Bits,
    cos: [[f32; 8]; 8],
    q: [[u16; 64]; 2],
    dc: [[(u16, u8); 256]; 2],
    ac: [[(u16, u8); 256]; 2],
}

impl Encoder {
    /// One 8x8 block of samples (0..255), with the DC it follows; returns its DC.
    fn block(&mut self, s: &[f32; 64], table: usize, prev_dc: i32) -> i32 {
        let mut tmp = [0f32; 64];
        // Rows, then columns.
        for y in 0..8 {
            for u in 0..8 {
                let mut a = 0.0;
                for x in 0..8 {
                    a += self.cos[u][x] * (s[y * 8 + x] - 128.0);
                }
                tmp[y * 8 + u] = a;
            }
        }
        let mut q = [0i32; 64];
        for u in 0..8 {
            for v in 0..8 {
                let mut a = 0.0;
                for y in 0..8 {
                    a += self.cos[v][y] * tmp[y * 8 + u];
                }
                let i = v * 8 + u;
                q[i] = (a / self.q[table][i] as f32).round() as i32;
            }
        }
        let dc = q[0];
        let (size, bits) = magnitude(dc - prev_dc);
        let (c, l) = self.dc[table][size as usize];
        self.bits.put(c as u32, l);
        self.bits.put(bits, size);
        let mut run = 0u8;
        for &k in ZIGZAG.iter().skip(1) {
            let v = q[k];
            if v == 0 {
                run += 1;
                continue;
            }
            while run > 15 {
                let (c, l) = self.ac[table][0xF0];
                self.bits.put(c as u32, l);
                run -= 16;
            }
            let (size, bits) = magnitude(v);
            let (c, l) = self.ac[table][((run << 4) | size) as usize];
            self.bits.put(c as u32, l);
            self.bits.put(bits, size);
            run = 0;
        }
        if run > 0 {
            let (c, l) = self.ac[table][0x00];
            self.bits.put(c as u32, l);
        }
        dc
    }
}

fn segment(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
}

/// `rgb` (three bytes a pixel, `width` by `height`) as a baseline JFIF JPEG.
pub fn encode(rgb: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || width > 65_535 || height > 65_535 {
        return Err(format!("cannot write a {width} by {height} JPEG"));
    }
    if rgb.len() < (width as usize) * (height as usize) * 3 {
        return Err("fewer pixels than the size says".into());
    }
    let (w, h) = (width as usize, height as usize);
    let q = [scaled(&LUMA_Q, quality), scaled(&CHROMA_Q, quality)];
    let mut out = Vec::with_capacity(w * h / 3 + 1024);
    out.extend_from_slice(&[0xFF, 0xD8]);
    segment(
        &mut out,
        0xE0,
        b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00",
    );
    for (i, t) in q.iter().enumerate() {
        let mut body = vec![i as u8];
        body.extend(ZIGZAG.iter().map(|&k| t[k] as u8));
        segment(&mut out, 0xDB, &body);
    }
    let mut sof = vec![8];
    sof.extend_from_slice(&(height as u16).to_be_bytes());
    sof.extend_from_slice(&(width as u16).to_be_bytes());
    sof.extend_from_slice(&[3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    segment(&mut out, 0xC0, &sof);
    for (class_id, bits, vals) in [
        (0x00u8, &DC_LUMA_BITS, &DC_VALS[..]),
        (0x10, &AC_LUMA_BITS, &AC_LUMA_VALS[..]),
        (0x01, &DC_CHROMA_BITS, &DC_VALS[..]),
        (0x11, &AC_CHROMA_BITS, &AC_CHROMA_VALS[..]),
    ] {
        let mut body = vec![class_id];
        body.extend_from_slice(bits);
        body.extend_from_slice(vals);
        segment(&mut out, 0xC4, &body);
    }
    segment(&mut out, 0xDA, &[3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);
    let mut e = Encoder {
        bits: Bits { out, acc: 0, n: 0 },
        cos: cos_table(),
        q,
        dc: [
            codes(&DC_LUMA_BITS, &DC_VALS),
            codes(&DC_CHROMA_BITS, &DC_VALS),
        ],
        ac: [
            codes(&AC_LUMA_BITS, &AC_LUMA_VALS),
            codes(&AC_CHROMA_BITS, &AC_CHROMA_VALS),
        ],
    };
    // A pixel's Y, Cb and Cr, the picture's edge repeated past it.
    let ycc = |x: usize, y: usize| -> [f32; 3] {
        let i = (y.min(h - 1) * w + x.min(w - 1)) * 3;
        let (r, g, b) = (rgb[i] as f32, rgb[i + 1] as f32, rgb[i + 2] as f32);
        [
            0.299 * r + 0.587 * g + 0.114 * b,
            -0.168_736 * r - 0.331_264 * g + 0.5 * b + 128.0,
            0.5 * r - 0.418_688 * g - 0.081_312 * b + 128.0,
        ]
    };
    let mut dc = [0i32; 3];
    let mut ys = [[0f32; 64]; 4];
    let (mut cb, mut cr) = ([0f32; 64], [0f32; 64]);
    for my in (0..h).step_by(16) {
        for mx in (0..w).step_by(16) {
            cb.fill(0.0);
            cr.fill(0.0);
            for dy in 0..16 {
                for dx in 0..16 {
                    let [y, b, r] = ycc(mx + dx, my + dy);
                    ys[(dy / 8) * 2 + dx / 8][(dy % 8) * 8 + dx % 8] = y;
                    let k = (dy / 2) * 8 + dx / 2;
                    cb[k] += b / 4.0;
                    cr[k] += r / 4.0;
                }
            }
            for blk in &ys {
                dc[0] = e.block(blk, 0, dc[0]);
            }
            dc[1] = e.block(&cb, 1, dc[1]);
            dc[2] = e.block(&cr, 1, dc[2]);
        }
    }
    e.bits.flush();
    let mut out = e.bits.out;
    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        vesper_core::photo::decode_jpeg(bytes).unwrap()
    }

    #[test]
    fn the_tables_are_whole() {
        let sum = |b: &[u8; 16]| b.iter().map(|n| *n as usize).sum::<usize>();
        assert_eq!(sum(&AC_LUMA_BITS), AC_LUMA_VALS.len());
        assert_eq!(sum(&AC_CHROMA_BITS), AC_CHROMA_VALS.len());
        assert_eq!(sum(&DC_LUMA_BITS), DC_VALS.len());
        assert_eq!(sum(&DC_CHROMA_BITS), DC_VALS.len());
    }

    #[test]
    fn a_solid_colour_comes_back_the_same_colour() {
        for c in [[0u8, 0, 0], [255, 255, 255], [200, 40, 30], [20, 120, 220]] {
            let rgb = c.repeat(37 * 21);
            let jpg = encode(&rgb, 37, 21, QUALITY).unwrap();
            let (w, h, px) = decode(&jpg);
            assert_eq!((w, h), (37, 21));
            for p in px.chunks_exact(3) {
                for k in 0..3 {
                    assert!(
                        (p[k] as i32 - c[k] as i32).abs() <= 4,
                        "{c:?} came back as {p:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_gradient_comes_back_close_at_odd_sizes() {
        for (w, h) in [(1u32, 1u32), (17, 9), (64, 48), (161, 83)] {
            let rgb: Vec<u8> = (0..h)
                .flat_map(|y| {
                    (0..w).flat_map(move |x| [(x * 255 / w) as u8, (y * 255 / h) as u8, 90])
                })
                .collect();
            let jpg = encode(&rgb, w, h, QUALITY).unwrap();
            let (dw, dh, px) = decode(&jpg);
            assert_eq!((dw, dh), (w, h));
            // Mean absolute error per channel: small, even where the colour steps 15 levels a
            // pixel (17 wide) and the colour is halved each way.
            let err: f64 = rgb
                .iter()
                .zip(&px)
                .map(|(a, b)| (*a as f64 - *b as f64).abs())
                .sum::<f64>()
                / rgb.len() as f64;
            assert!(err < 4.0, "{w}x{h}: mean error {err}");
        }
    }

    #[test]
    fn noise_takes_every_code_and_still_decodes() {
        // Pseudo-random pixels: large coefficients, long runs, 0xFF bytes to stuff.
        let mut x = 0x2545_F491u32;
        let rgb: Vec<u8> = (0..96 * 64 * 3)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x >> 24) as u8
            })
            .collect();
        let jpg = encode(&rgb, 96, 64, QUALITY).unwrap();
        let (w, h, _) = decode(&jpg);
        assert_eq!((w, h), (96, 64));
    }

    /// The kiosk's tests draw a photo the hub would send: this encoder's solid red, 64 by 36,
    /// committed (re-bless with `VESPER_BLESS=1 cargo test -p vesper-server kiosk_photo`).
    #[test]
    fn the_kiosk_photo_fixture_is_this_encoders() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/photos/red-64x36.jpg");
        let now = encode(&[210u8, 30, 30].repeat(64 * 36), 64, 36, QUALITY).unwrap();
        if std::env::var("VESPER_BLESS").is_ok() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &now).unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap_or_default(), now);
    }

    #[test]
    fn nothing_to_write_is_an_error() {
        assert!(encode(&[], 0, 0, QUALITY).is_err());
        assert!(encode(&[1, 2, 3], 2, 2, QUALITY).is_err());
    }
}
