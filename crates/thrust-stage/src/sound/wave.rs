use lewton::inside_ogg::OggStreamReader;
use std::io::Cursor;
use std::sync::Arc;
use thrust_audio::{Frame, Track};
use thrust_core::{Error, Result};

const LONG: f32 = 10.0;
const PAGE: usize = 27;

pub type Reader = OggStreamReader<Cursor<Arc<[u8]>>>;

pub enum Body {
    Whole(Vec<i16>),
    Long(Arc<[u8]>),
    Packed(Track),
}

pub struct Wave {
    pub body: Body,
    pub channels: usize,
    pub rate: f32,
    pub seconds: f32,
}

#[derive(Clone, Copy)]
enum Kind {
    Whole(usize),
    Real(usize),
}

fn broken(reason: impl std::fmt::Display) -> Error {
    Error::new("stage.sound", reason.to_string())
}

pub fn open(bytes: Arc<[u8]>) -> Result<Reader> {
    OggStreamReader::new(Cursor::new(bytes)).map_err(broken)
}

pub fn frame_of(samples: &[i16]) -> Frame {
    let level = |sample: i16| f32::from(sample) / 32768.0;
    match samples {
        [] => [0.0; 2],
        [one] => [level(*one); 2],
        [left, right, ..] => [level(*left), level(*right)],
    }
}

pub fn whole(level: f32) -> i16 {
    (level.clamp(-1.0, 1.0) * 32767.0) as i16
}

fn length(bytes: &[u8]) -> Option<u64> {
    let last = bytes.windows(4).rposition(|piece| piece == b"OggS")?;
    let page = bytes.get(last..last + PAGE)?;
    let end = u64::from_le_bytes(page[6..14].try_into().ok()?);
    (end > 0 && end < u64::MAX).then_some(end)
}

fn sample(piece: &[u8], kind: Kind) -> i16 {
    let real = |value: f64| (value * 32768.0).round() as i16;
    match (kind, piece) {
        (Kind::Whole(1), [byte]) => (i16::from(*byte) - 128) * 256,
        (Kind::Whole(_), [.., low, high]) => i16::from_le_bytes([*low, *high]),
        (Kind::Real(4), [a, b, c, d]) => real(f64::from(f32::from_le_bytes([*a, *b, *c, *d]))),
        (Kind::Real(_), [a, b, c, d, e, f, g, h]) => {
            real(f64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]))
        }
        _ => 0,
    }
}

impl Wave {
    pub fn read(bytes: Vec<u8>) -> Result<Self> {
        if bytes.starts_with(b"OggS") {
            Self::from_ogg(bytes.into())
        } else if !bytes.starts_with(b"RIFF") {
            Self::from_packed(bytes)
        } else {
            Self::from_wav(&bytes)
        }
    }

    fn new(samples: Vec<i16>, channels: usize, rate: f32) -> Result<Self> {
        let frames = samples.len() / channels.max(1);
        if frames == 0 || rate <= 0.0 {
            return Err(broken("no sound in the file"));
        }
        Ok(Self {
            body: Body::Whole(samples),
            channels,
            rate,
            seconds: frames as f32 / rate,
        })
    }

    fn from_ogg(bytes: Arc<[u8]>) -> Result<Self> {
        let mut reader = open(bytes.clone())?;
        let rate = reader.ident_hdr.audio_sample_rate as f32;
        let channels = usize::from(reader.ident_hdr.audio_channels);
        if let Some(frames) = length(&bytes)
            && frames as f32 / rate > LONG
        {
            return Ok(Self {
                body: Body::Long(bytes),
                channels,
                rate,
                seconds: (frames as f64 / f64::from(rate)) as f32,
            });
        }
        let mut samples = Vec::new();
        while let Some(packet) = reader.read_dec_packet_itl().map_err(broken)? {
            samples.extend(packet);
        }
        samples.shrink_to_fit();
        Self::new(samples, channels, rate)
    }

    fn from_packed(bytes: Vec<u8>) -> Result<Self> {
        let track = Track::open(bytes).map_err(|_| broken("not a WAV, OGG, MP3 or FLAC file"))?;
        let rate = track.rate() as f32;
        if let Some(frames) = track.frames().filter(|frames| *frames as f32 / rate > LONG) {
            return Ok(Self {
                body: Body::Packed(track),
                channels: 2,
                rate,
                seconds: (frames as f64 / f64::from(rate)) as f32,
            });
        }
        let frames = track.decode()?;
        if frames.iter().all(|[left, right]| left == right) {
            return Self::new(frames.iter().map(|[level, _]| whole(*level)).collect(), 1, rate);
        }
        Self::new(frames.into_iter().flatten().map(whole).collect(), 2, rate)
    }

    fn from_wav(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err(broken("a damaged WAV file"));
        }
        let (mut format, mut rest) = (None, &bytes[12..]);
        while let Some((header, body)) = rest.split_first_chunk::<8>() {
            let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
            let chunk = &body[..size.min(body.len())];
            match &header[..4] {
                b"fmt " => format = Some(described(chunk)?),
                b"data" => {
                    let (kind, channels, rate) = format.ok_or_else(|| broken("a damaged WAV file"))?;
                    let (Kind::Whole(wide) | Kind::Real(wide)) = kind;
                    let pieces = chunk.chunks_exact(wide);
                    return Self::new(pieces.map(|piece| sample(piece, kind)).collect(), channels, rate);
                }
                _ => {}
            }
            rest = body.get(size.saturating_add(size & 1)..).unwrap_or(&[]);
        }
        Err(broken("no sound in the file"))
    }

    pub fn frames(&self) -> usize {
        match &self.body {
            Body::Whole(samples) => samples.len() / self.channels,
            Body::Long(_) | Body::Packed(_) => (f64::from(self.seconds) * f64::from(self.rate)) as usize,
        }
    }
}

fn described(chunk: &[u8]) -> Result<(Kind, usize, f32)> {
    let short = |at: usize| {
        chunk
            .get(at..at + 2)
            .map(|two| u16::from_le_bytes([two[0], two[1]]))
    };
    let unknown = || broken("this kind of WAV is not supported, save it with 16 bits");
    let (Some(code), Some(channels), Some(bits)) = (short(0), short(2), short(14)) else {
        return Err(broken("a damaged WAV file"));
    };
    let rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as f32;
    let code = if code == 0xfffe {
        short(24).ok_or_else(unknown)?
    } else {
        code
    };
    let kind = match (code, bits) {
        (1, 8 | 16 | 24 | 32) => Kind::Whole(usize::from(bits / 8)),
        (3, 32 | 64) => Kind::Real(usize::from(bits / 8)),
        _ => return Err(unknown()),
    };
    if channels == 0 {
        return Err(broken("a damaged WAV file"));
    }
    Ok((kind, usize::from(channels), rate))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub mod tests {
    use super::*;

    pub fn wav(code: u16, bits: u16, channels: u16, rate: u32, data: &[u8]) -> Vec<u8> {
        let line = channels * bits / 8;
        let mut bytes = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
        bytes.extend(code.to_le_bytes());
        bytes.extend(channels.to_le_bytes());
        bytes.extend(rate.to_le_bytes());
        bytes.extend((rate * u32::from(line)).to_le_bytes());
        bytes.extend(line.to_le_bytes());
        bytes.extend(bits.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
        bytes
    }

    #[test]
    fn every_common_wav_is_read_with_both_sides() {
        let half = 16_384i32;
        let kinds = [
            (1, 16, [half as i16, -half as i16].map(i16::to_le_bytes).concat()),
            (1, 24, vec![0, 0, 0x40, 0, 0, 0xc0]),
            (1, 32, [half << 16, -half << 16].map(i32::to_le_bytes).concat()),
            (1, 8, vec![192, 64]),
            (3, 32, [0.5f32, -0.5].map(f32::to_le_bytes).concat()),
            (3, 64, [0.5f64, -0.5].map(f64::to_le_bytes).concat()),
        ];
        for (code, bits, data) in kinds {
            let wave = Wave::read(wav(code, bits, 2, 1000, &data)).unwrap();
            let Body::Whole(samples) = &wave.body else {
                panic!("{bits}");
            };
            assert_eq!(frame_of(samples), [0.5, -0.5], "{code} {bits}");
            assert_eq!((wave.frames(), wave.channels), (1, 2));
        }
    }

    #[test]
    fn broken_files_are_refused() {
        for bytes in [b"RIFF".to_vec(), b"OggS".to_vec(), wav(1, 16, 0, 1000, &[0; 4])] {
            assert!(Wave::read(bytes).is_err());
        }
        assert!(Wave::read(wav(1, 16, 1, 1000, &[])).is_err());
        assert!(Wave::read(wav(6, 8, 1, 1000, &[0; 4])).is_err());
    }
}
