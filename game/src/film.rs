//! Video files: H.264 pictures in an MP4, written while they come in.
use openh264::encoder::{BitRate, Complexity, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, RateControlMode, UsageType, VuiConfig};
use openh264::formats::YUVSource;
use openh264::OpenH264API;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

/// Pictures per second.
pub const RATE: u32 = 30;

/// One picture in the colors of videos (BT.709): brightness for each pixel, and color for each four.
struct Frame {
    size: [usize; 2],
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}
impl Frame {
    /// `row` is the length of a row in bytes, four for each pixel.
    fn read(&mut self, raw: &[u8], row: usize, blue_first: bool) {
        let [w, h] = self.size;
        let (r, b) = if blue_first { (2, 0) } else { (0, 2) };
        // Four threads share the rows, in even numbers because two rows have their color in common.
        let part = h.div_ceil(8) * 2;
        let luma = move |raw: &[u8], out: &mut [u8]| {
            for (line, out) in raw.chunks(row).zip(out.chunks_exact_mut(w)) {
                for (p, out) in line[..w * 4].chunks_exact(4).zip(out) {
                    // 16 to 235, in 1/65536.
                    *out = ((p[r] as u32 * 11966 + p[1] as u32 * 40254 + p[b] as u32 * 4064 + (16 << 16) + 32768) >> 16) as u8;
                }
            }
        };
        let color = move |raw: &[u8], u: &mut [u8], v: &mut [u8]| {
            for ((two, u), v) in raw.chunks(row * 2).zip(u.chunks_exact_mut(w / 2)).zip(v.chunks_exact_mut(w / 2)) {
                let (a, c) = (&two[..w * 4], &two[row..][..w * 4]);
                for x in 0..w / 2 {
                    let sum = |k: usize| (a[x * 8 + k] as i32 + a[x * 8 + 4 + k] as i32 + c[x * 8 + k] as i32 + c[x * 8 + 4 + k] as i32) / 4;
                    let (r, g, b) = (sum(r), sum(1), sum(b));
                    u[x] = ((r * -6596 + g * -22189 + b * 28784 + (128 << 16) + 32768) >> 16).clamp(16, 240) as u8;
                    v[x] = ((r * 28784 + g * -26145 + b * -2639 + (128 << 16) + 32768) >> 16).clamp(16, 240) as u8;
                }
            }
        };
        std::thread::scope(|s| {
            let planes = self.y.chunks_mut(part * w).zip(self.u.chunks_mut(part * w / 4)).zip(self.v.chunks_mut(part * w / 4));
            for (raw, ((y, u), v)) in raw.chunks(part * row).zip(planes) {
                s.spawn(move || {
                    luma(raw, y);
                    color(raw, u, v);
                });
            }
        });
    }
}
impl YUVSource for Frame {
    fn dimensions(&self) -> (usize, usize) {
        (self.size[0], self.size[1])
    }
    fn strides(&self) -> (usize, usize, usize) {
        (self.size[0], self.size[0] / 2, self.size[0] / 2)
    }
    fn y(&self) -> &[u8] {
        &self.y
    }
    fn u(&self) -> &[u8] {
        &self.u
    }
    fn v(&self) -> &[u8] {
        &self.v
    }
}

/// A video that is being written.
pub struct Film {
    out: BufWriter<File>,
    encoder: Encoder,
    frame: Frame,
    /// For each picture: its size in the file, when it is shown (counted in pictures), and whether
    /// it stands on its own.
    pictures: Vec<(u32, u32, bool)>,
    sps: Vec<u8>,
    pps: Vec<u8>,
    written: u64,
}
/// Where the first picture starts: behind `ftyp` and the head of `mdat`.
const START: u64 = 28 + 16;

fn wrong(e: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

impl Film {
    /// Both sides of the size must be even.
    pub fn new(path: &Path, size: [u32; 2]) -> std::io::Result<Self> {
        let [w, h] = size.map(|s| s as usize);
        let config = EncoderConfig::new()
            .bitrate(BitRate::from_bps((w * h) as u32 * 8))
            .max_frame_rate(FrameRate::from_hz(RATE as f32))
            .rate_control_mode(RateControlMode::Quality)
            .usage_type(UsageType::CameraVideoRealTime)
            .skip_frames(false)
            .intra_frame_period(IntraFramePeriod::from_num_frames(RATE * 2))
            // Threads only help with pictures that are cut into slices, here of at most this many bytes.
            .num_threads(4)
            .max_slice_len(20_000)
            .complexity(Complexity::Low)
            .vui(VuiConfig::bt709());
        let encoder = Encoder::with_api_config(OpenH264API::from_source(), config).map_err(wrong)?;
        let mut out = BufWriter::new(File::create(path)?);
        out.write_all(&atom(b"ftyp", |b| b.extend_from_slice(b"isom\0\0\x02\0isomavc1mp41")))?;
        out.write_all(&[0; 16])?;
        let frame = Frame { size: [w, h], y: vec![0; w * h], u: vec![0; w * h / 4], v: vec![0; w * h / 4] };
        Ok(Self { out, encoder, frame, pictures: Vec::new(), sps: Vec::new(), pps: Vec::new(), written: 0 })
    }

    /// Adds a picture that is shown from `at` on, counted in 1/30 s.
    pub fn add(&mut self, raw: &[u8], row: usize, blue_first: bool, at: u32) -> std::io::Result<()> {
        self.frame.read(raw, row, blue_first);
        let bits = self.encoder.encode(&self.frame).map_err(wrong)?;
        let (mut size, mut key) = (0, false);
        for l in 0..bits.num_layers() {
            let Some(layer) = bits.layer(l) else { continue };
            for n in 0..layer.nal_count() {
                let Some(nal) = layer.nal_unit(n) else { continue };
                let nal = &nal[if nal.starts_with(&[0, 0, 0, 1]) { 4 } else { 3 }..];
                match nal.first().map_or(0, |b| b & 31) {
                    7 => self.sps = nal.to_vec(),
                    8 => self.pps = nal.to_vec(),
                    kind => {
                        key |= kind == 5;
                        self.out.write_all(&(nal.len() as u32).to_be_bytes())?;
                        self.out.write_all(nal)?;
                        size += 4 + nal.len() as u32;
                    }
                }
            }
        }
        if size > 0 {
            self.pictures.push((size, at, key));
            self.written += size as u64;
        }
        Ok(())
    }

    /// Writes the table of contents, without which no player can open the file.
    pub fn finish(mut self) -> std::io::Result<()> {
        if self.pictures.is_empty() || self.sps.len() < 4 {
            return Err(wrong("the film has no pictures"));
        }
        let moov = self.contents();
        self.out.write_all(&moov)?;
        self.out.seek(SeekFrom::Start(START - 16))?;
        self.out.write_all(&1u32.to_be_bytes())?;
        self.out.write_all(b"mdat")?;
        self.out.write_all(&(self.written + 16).to_be_bytes())?;
        self.out.flush()
    }

    fn contents(&self) -> Vec<u8> {
        let [w, h] = self.frame.size.map(|s| s as u16);
        // How long each picture stays. The last one stays as long as one picture does.
        let stay: Vec<u32> = self.pictures.iter().zip(self.pictures.iter().skip(1).map(|p| p.1).chain([self.pictures.last().unwrap().1 + 1])).map(|(p, next)| next.saturating_sub(p.1).max(1)).collect();
        let long: u32 = stay.iter().sum();
        let put = |b: &mut Vec<u8>, n: &[u32]| n.iter().for_each(|n| b.extend_from_slice(&n.to_be_bytes()));
        let matrix = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];
        atom(b"moov", |b| {
            b.extend(atom(b"mvhd", |b| {
                put(b, &[0, 0, 0, RATE, long, 0x10000, 0x0100_0000, 0, 0]);
                put(b, &matrix);
                put(b, &[0, 0, 0, 0, 0, 0, 2]);
            }));
            b.extend(atom(b"trak", |b| {
                b.extend(atom(b"tkhd", |b| {
                    put(b, &[3, 0, 0, 1, 0, long, 0, 0, 0, 0]);
                    put(b, &matrix);
                    put(b, &[(w as u32) << 16, (h as u32) << 16]);
                }));
                b.extend(atom(b"mdia", |b| {
                    b.extend(atom(b"mdhd", |b| put(b, &[0, 0, 0, RATE, long, 0x55c4_0000])));
                    b.extend(atom(b"hdlr", |b| {
                        put(b, &[0, 0]);
                        b.extend_from_slice(b"vide");
                        put(b, &[0, 0, 0]);
                        b.extend_from_slice(b"video\0");
                    }));
                    b.extend(atom(b"minf", |b| {
                        b.extend(atom(b"vmhd", |b| put(b, &[1, 0, 0])));
                        b.extend(atom(b"dinf", |b| {
                            b.extend(atom(b"dref", |b| {
                                put(b, &[0, 1]);
                                b.extend(atom(b"url ", |b| put(b, &[1])));
                            }))
                        }));
                        b.extend(atom(b"stbl", |b| self.table(b, &stay, w, h)));
                    }));
                }));
            }));
        })
    }

    fn table(&self, b: &mut Vec<u8>, stay: &[u32], w: u16, h: u16) {
        let put = |b: &mut Vec<u8>, n: &[u32]| n.iter().for_each(|n| b.extend_from_slice(&n.to_be_bytes()));
        b.extend(atom(b"stsd", |b| {
            put(b, &[0, 1]);
            b.extend(atom(b"avc1", |b| {
                put(b, &[0, 1, 0, 0, 0, 0]);
                b.extend_from_slice(&w.to_be_bytes());
                b.extend_from_slice(&h.to_be_bytes());
                put(b, &[0x48_0000, 0x48_0000, 0]);
                b.extend_from_slice(&[0, 1]);
                b.extend_from_slice(&[0; 32]);
                b.extend_from_slice(&[0, 24, 0xff, 0xff]);
                b.extend(atom(b"avcC", |b| {
                    b.extend_from_slice(&[1, self.sps[1], self.sps[2], self.sps[3], 0xff, 0xe1]);
                    b.extend_from_slice(&(self.sps.len() as u16).to_be_bytes());
                    b.extend_from_slice(&self.sps);
                    b.push(1);
                    b.extend_from_slice(&(self.pps.len() as u16).to_be_bytes());
                    b.extend_from_slice(&self.pps);
                }));
                b.extend(atom(b"colr", |b| b.extend_from_slice(b"nclx\0\x01\0\x01\0\x01\0")));
            }));
        }));
        b.extend(atom(b"stts", |b| {
            let mut runs: Vec<[u32; 2]> = Vec::new();
            for s in stay {
                match runs.last_mut() {
                    Some(r) if r[1] == *s => r[0] += 1,
                    _ => runs.push([1, *s]),
                }
            }
            put(b, &[0, runs.len() as u32]);
            runs.iter().for_each(|r| put(b, r));
        }));
        b.extend(atom(b"stss", |b| {
            let keys: Vec<u32> = self.pictures.iter().zip(1..).filter(|p| p.0 .2).map(|p| p.1).collect();
            put(b, &[0, keys.len() as u32]);
            put(b, &keys);
        }));
        // All pictures lie behind each other in one piece.
        let n = self.pictures.len() as u32;
        b.extend(atom(b"stsc", |b| put(b, &[0, 1, 1, n, 1])));
        b.extend(atom(b"stsz", |b| {
            put(b, &[0, 0, n]);
            self.pictures.iter().for_each(|p| put(b, &[p.0]));
        }));
        b.extend(atom(b"stco", |b| put(b, &[0, 1, START as u32])));
    }
}

fn atom(name: &[u8; 4], fill: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut b = vec![0; 4];
    b.extend_from_slice(name);
    fill(&mut b);
    let size = b.len() as u32;
    b[..4].copy_from_slice(&size.to_be_bytes());
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_is_written() {
        let path = std::env::temp_dir().join(format!("nexevolution-film-{}.mp4", std::process::id()));
        let (w, h) = (320usize, 180usize);
        let mut f = Film::new(&path, [w as u32, h as u32]).unwrap();
        for n in 0..70u32 {
            let raw: Vec<u8> = (0..w * h).flat_map(|i| [(i % w) as u8, (n * 3) as u8, 200, 255]).collect();
            // One picture is missing, so the one before it stays twice as long.
            f.add(&raw, w * 4, true, if n < 40 { n } else { n + 1 }).unwrap();
        }
        assert_eq!(f.pictures.len(), 70);
        assert!(f.pictures[0].2 && f.pictures.iter().filter(|p| p.2).count() >= 2);
        f.finish().unwrap();
        let raw = std::fs::read(&path).unwrap();
        // The boxes fill the file exactly.
        let big = u64::from_be_bytes(raw[36..44].try_into().unwrap()) as usize;
        assert_eq!((&raw[4..8], &raw[32..36], &raw[28 + big + 4..28 + big + 8]), (&b"ftyp"[..], &b"mdat"[..], &b"moov"[..]));
        let last = u32::from_be_bytes(raw[28 + big..28 + big + 4].try_into().unwrap()) as usize;
        assert_eq!(28 + big + last, raw.len());
        if std::env::var_os("KEEP_FILM").is_none() {
            std::fs::remove_file(&path).unwrap();
        }
    }
}
