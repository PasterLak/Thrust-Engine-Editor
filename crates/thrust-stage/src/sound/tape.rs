use super::wave::{Body, Reader, Wave, frame_of, open, whole};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::thread;
use thrust_audio::{Frame, Track};
use thrust_core::Result;

const PIECE: usize = 8192;
const AHEAD: usize = 4;

enum Next {
    Heard(Frame),
    Late,
    End,
}

struct Feed {
    pieces: Receiver<Vec<i16>>,
    piece: Vec<i16>,
    used: usize,
}

pub struct Tape {
    wave: Arc<Wave>,
    feed: Option<Feed>,
    index: usize,
    again: bool,
    share: f64,
    from: Frame,
    to: Frame,
    waits: bool,
    pub ended: bool,
}

fn jump(reader: &mut Reader, start: u64, channels: usize) -> Option<(Vec<i16>, usize)> {
    reader.seek_absgp_pg(start).ok()?;
    let mut held = Vec::new();
    loop {
        held.extend(reader.read_dec_packet_itl().ok()??);
        if let Some(end) = reader.get_last_absgp() {
            let begins = end.saturating_sub((held.len() / channels) as u64);
            let early = start.saturating_sub(begins) as usize * channels;
            let ready = held.split_off(early.min(held.len()));
            return Some((ready, early - held.len()));
        }
    }
}

fn unpack(bytes: &Arc<[u8]>, mut start: u64, again: bool, pieces: &SyncSender<Vec<i16>>) {
    loop {
        let Ok(mut reader) = open(bytes.clone()) else {
            return;
        };
        let channels = usize::from(reader.ident_hdr.audio_channels);
        let (mut piece, mut early) = (Vec::with_capacity(PIECE * 2), 0);
        if start > 0 {
            let Some((ready, left)) = jump(&mut reader, start, channels) else {
                return;
            };
            (piece, early) = (ready, left);
        }
        let mut any = start > 0;
        while let Ok(Some(packet)) = reader.read_dec_packet_itl() {
            any |= !packet.is_empty();
            let skipped = early.min(packet.len());
            early -= skipped;
            piece.extend_from_slice(&packet[skipped..]);
            if piece.len() >= PIECE {
                let full = std::mem::replace(&mut piece, Vec::with_capacity(PIECE * 2));
                if pieces.send(full).is_err() {
                    return;
                }
            }
        }
        if pieces.send(piece).is_err() || !again || !any {
            return;
        }
        start = 0;
    }
}

fn play(track: &Track, mut start: u64, again: bool, pieces: &SyncSender<Vec<i16>>) -> Result<()> {
    let mut block = [[0.0; 2]; PIECE / 2];
    loop {
        let mut reader = track.reader()?;
        if start > 0 {
            reader.seek(start)?;
        }
        let mut any = start > 0;
        loop {
            let count = reader.read(&mut block)?;
            any |= count > 0;
            let piece = block[..count].iter().flatten().map(|level| whole(*level));
            if pieces.send(piece.collect()).is_err() {
                return Ok(());
            }
            if count < block.len() {
                break;
            }
        }
        if !again || !any {
            return Ok(());
        }
        start = 0;
    }
}

impl Tape {
    pub fn new(wave: Arc<Wave>, at: f32, again: bool) -> Self {
        let index = (f64::from(at.max(0.0)) * f64::from(wave.rate)) as usize;
        let index = index.min(wave.frames().saturating_sub(1));
        let (sender, pieces) = sync_channel(AHEAD);
        let start = index as u64;
        let is_fed = match &wave.body {
            Body::Whole(_) => false,
            Body::Long(bytes) => {
                let bytes = bytes.clone();
                thread::spawn(move || unpack(&bytes, start, again, &sender));
                true
            }
            Body::Packed(track) => {
                let track = track.clone();
                thread::spawn(move || {
                    if let Err(error) = play(&track, start, again, &sender) {
                        eprintln!("{error}");
                    }
                });
                true
            }
        };
        let feed = is_fed.then(|| Feed {
            pieces,
            piece: Vec::new(),
            used: 0,
        });
        Self {
            wave,
            feed,
            index,
            again,
            share: 1.0,
            from: [0.0; 2],
            to: [0.0; 2],
            waits: true,
            ended: false,
        }
    }

    fn next(&mut self) -> Next {
        let channels = self.wave.channels;
        if let Some(feed) = &mut self.feed {
            loop {
                if let Some(samples) = feed.piece.get(feed.used..feed.used + channels) {
                    feed.used += channels;
                    return Next::Heard(frame_of(samples));
                }
                match feed.pieces.try_recv() {
                    Ok(piece) => (feed.piece, feed.used) = (piece, 0),
                    Err(TryRecvError::Empty) => return Next::Late,
                    Err(TryRecvError::Disconnected) => return Next::End,
                }
            }
        }
        let Body::Whole(samples) = &self.wave.body else {
            return Next::End;
        };
        if self.again && self.index * channels >= samples.len() {
            self.index = 0;
        }
        let start = self.index * channels;
        self.index += 1;
        samples
            .get(start..start + channels)
            .map_or(Next::End, |samples| Next::Heard(frame_of(samples)))
    }

    pub fn sample(&mut self, pace: f32, rate: f32) -> Frame {
        while self.share >= 1.0 && !self.ended {
            match self.next() {
                Next::Heard(frame) => {
                    self.from = if self.waits { frame } else { self.to };
                    (self.to, self.waits) = (frame, false);
                    self.share -= 1.0;
                }
                Next::Late => return [0.0; 2],
                Next::End => self.ended = true,
            }
        }
        if self.ended {
            return [0.0; 2];
        }
        let share = self.share as f32;
        self.share += f64::from(pace) * f64::from(self.wave.rate) / f64::from(rate);
        [0, 1].map(|side| self.from[side] + (self.to[side] - self.from[side]) * share)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::wave::tests::wav;
    use super::*;

    fn steps() -> Arc<Wave> {
        let data: Vec<u8> = (0..1000i16).flat_map(|step| (step * 32).to_le_bytes()).collect();
        Arc::new(Wave::read(wav(1, 16, 1, 1000, &data)).unwrap())
    }

    #[test]
    fn a_tape_begins_where_it_is_told_and_follows_the_pace() {
        let mut tape = Tape::new(steps(), 0.5, false);
        let number = |frame: Frame| frame[0] * 1024.0;
        assert!((number(tape.sample(1.0, 1000.0)) - 500.0).abs() < 1.5);
        for _ in 0..99 {
            tape.sample(2.0, 1000.0);
        }
        assert!((number(tape.sample(1.0, 1000.0)) - 699.0).abs() < 2.5);
        let left = (0..1000).take_while(|_| {
            tape.sample(1.0, 1000.0);
            !tape.ended
        });
        assert!((290..=305).contains(&left.count()));
    }

    #[test]
    fn a_repeated_tape_never_ends() {
        let mut tape = Tape::new(steps(), 0.0, true);
        (0..2500).for_each(|_| {
            tape.sample(1.0, 1000.0);
        });
        assert!(!tape.ended);
    }

    #[test]
    fn mp3_and_flac_are_read_too() {
        for (bytes, seconds) in [
            (&include_bytes!("tone.mp3")[..], 0.4),
            (include_bytes!("tone.flac"), 0.1),
        ] {
            let wave = Wave::read(bytes.to_vec()).unwrap();
            assert!((wave.seconds - seconds).abs() < 0.1, "{}", wave.seconds);
        }
    }

    fn loud(file: &[u8], at: f32, seconds: f32) -> (f32, f32, bool) {
        let wave = Arc::new(Wave::read(file.to_vec()).unwrap());
        assert!(!matches!(wave.body, Body::Whole(_)) && (wave.seconds - 14.0).abs() < 0.1);
        let mut tape = Tape::new(wave, at, false);
        let (mut first, mut right) = (f32::MAX, 0.0f32);
        let mut count = 0;
        while !tape.ended && (count as f32) < seconds * 11_025.0 {
            let before = tape.share;
            let frame = tape.sample(0.999, 11_025.0);
            if tape.share == before && !tape.ended {
                thread::sleep(std::time::Duration::from_millis(1));
                continue;
            }
            count += 1;
            right = right.max(frame[1].abs());
            if frame[0].abs() > 0.2 {
                first = first.min(count as f32 / 11_025.0);
            }
        }
        (first, right, tape.ended)
    }

    #[test]
    fn long_music_is_unpacked_while_it_plays() {
        let files = [
            &include_bytes!("long.ogg")[..],
            include_bytes!("long.mp3"),
            include_bytes!("long.flac"),
        ];
        for file in files {
            let (first, right, ended) = loud(file, 0.0, 20.0);
            assert!(
                (first - 7.0).abs() < 0.1 && right < 0.05 && ended,
                "{first} {right}"
            );
            let (first, ..) = loud(file, 5.0, 20.0);
            assert!((first - 2.0).abs() < 0.02, "{first}");
            assert!(loud(file, 9.0, 1.0).0 < 0.1);
        }
    }

    #[test]
    fn long_music_begins_again_without_a_gap() {
        let wave = Arc::new(Wave::read(include_bytes!("long.mp3").to_vec()).unwrap());
        let frames = wave.frames();
        let mut tape = Tape::new(wave, 13.0, true);
        let (mut heard, mut quiet) = (0, 0);
        while heard < frames {
            let share = tape.share;
            tape.sample(0.999, 11_025.0);
            assert!(!tape.ended);
            if tape.share == share {
                quiet += 1;
                assert!(quiet < 20_000);
                thread::sleep(std::time::Duration::from_millis(1));
            } else {
                heard += 1;
            }
        }
    }
}
