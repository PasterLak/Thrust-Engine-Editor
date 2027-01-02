use thrust_core::Result;
use thrust_net::{Authority, Forecast, Guest, GuestState, Host, Link, Shot};

pub const HOST: u32 = 1;

pub enum News {
    Came(u32),
    Left(u32),
    Letter(u32, Vec<u8>),
    Murmur(u32, Vec<u8>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Line {
    Waiting,
    Open(u32),
    Closed(&'static str),
}

pub trait Wire: Send {
    fn update(&mut self, now: f64, shots: &[(u32, Shot)], news: &mut Vec<News>) -> Result<()>;
    fn write(&mut self, to: u32, letter: &[u8]) -> Result<()>;
    fn murmur(&mut self, bytes: &[u8]) -> Result<()>;
    fn line(&self) -> Line;
    fn seen(&self) -> Option<(&Shot, &Shot, f32)>;
    fn trip(&self) -> f32;
    fn drop_player(&mut self, player: u32, news: &mut Vec<News>) -> Result<()>;
    fn close(&mut self) -> Result<()>;
}

pub struct Hosting<L: Link>(pub Host<L>);

struct Desk<'a> {
    shots: &'a [(u32, Shot)],
    news: &'a mut Vec<News>,
}

fn seat(player: u8) -> u32 {
    u32::from(player) + HOST + 1
}

fn slot(seat: u32) -> Option<u8> {
    u8::try_from(seat.checked_sub(HOST + 1)?).ok()
}

impl Authority for Desk<'_> {
    fn join(&mut self, player: u8) {
        self.news.push(News::Came(seat(player)));
    }

    fn leave(&mut self, player: u8) {
        self.news.push(News::Left(seat(player)));
    }

    fn command(&mut self, _player: u8, _command: &[u8]) {}

    fn step(&mut self, _tick: u32) {}

    fn show(&mut self, player: u8, shot: &mut Shot) {
        let own = self.shots.iter().find(|(own, _)| *own == seat(player));
        for record in own.iter().flat_map(|(_, own)| own.records()) {
            shot.put(record.id, record.kind, record.bytes);
        }
    }

    fn letter(&mut self, player: u8, bytes: &[u8]) {
        self.news.push(News::Letter(seat(player), bytes.to_vec()));
    }

    fn murmur(&mut self, player: u8, bytes: &[u8]) {
        self.news.push(News::Murmur(seat(player), bytes.to_vec()));
    }
}

impl<L: Link + Send> Wire for Hosting<L>
where
    L::Address: Send,
{
    fn update(&mut self, now: f64, shots: &[(u32, Shot)], news: &mut Vec<News>) -> Result<()> {
        self.0.update(now, &mut Desk { shots, news }).map(|_| ())
    }

    fn write(&mut self, to: u32, letter: &[u8]) -> Result<()> {
        slot(to).map_or(Ok(()), |player| self.0.write(player, letter))
    }

    fn murmur(&mut self, _bytes: &[u8]) -> Result<()> {
        Ok(())
    }

    fn line(&self) -> Line {
        Line::Open(HOST)
    }

    fn seen(&self) -> Option<(&Shot, &Shot, f32)> {
        None
    }

    fn trip(&self) -> f32 {
        let trips = self.0.players().filter_map(|player| self.0.stats(player));
        trips.map(|own| own.trip).fold(0.0, f32::max)
    }

    fn drop_player(&mut self, player: u32, news: &mut Vec<News>) -> Result<()> {
        let mut desk = Desk { shots: &[], news };
        slot(player).map_or(Ok(()), |player| self.0.dismiss(player, &mut desk))
    }

    fn close(&mut self) -> Result<()> {
        let all: Vec<_> = self.0.players().collect();
        let mut news = Vec::new();
        all.into_iter()
            .try_for_each(|player| self.drop_player(seat(player), &mut news))
    }
}

pub struct Joined<L: Link>(pub Guest<L>);

struct Chair<'a>(&'a mut Vec<News>);

impl Forecast for Chair<'_> {
    fn command(&mut self, _tick: u32, _command: &mut Vec<u8>) {}

    fn restore(&mut self, _player: u8, _shot: &Shot) {}

    fn step(&mut self, _tick: u32, _command: &[u8]) {}

    fn letter(&mut self, bytes: &[u8]) {
        self.0.push(News::Letter(HOST, bytes.to_vec()));
    }

    fn murmur(&mut self, _bytes: &[u8]) {}
}

impl<L: Link + Send> Wire for Joined<L>
where
    L::Address: Send,
{
    fn update(&mut self, now: f64, _shots: &[(u32, Shot)], news: &mut Vec<News>) -> Result<()> {
        self.0.update(now, &mut Chair(news)).map(|_| ())
    }

    fn write(&mut self, _to: u32, letter: &[u8]) -> Result<()> {
        self.0.write(letter)
    }

    fn murmur(&mut self, bytes: &[u8]) -> Result<()> {
        self.0.murmur(bytes)
    }

    fn line(&self) -> Line {
        match (self.0.state(), self.0.player()) {
            (GuestState::Playing, Some(player)) => Line::Open(seat(player)),
            (GuestState::Asking | GuestState::Joining | GuestState::Playing, _) => Line::Waiting,
            (GuestState::Refused, _) => Line::Closed("full"),
            (GuestState::OtherVersion(_), _) => Line::Closed("version"),
            (GuestState::Closed, _) => Line::Closed("closed"),
        }
    }

    fn seen(&self) -> Option<(&Shot, &Shot, f32)> {
        self.0.seen()
    }

    fn trip(&self) -> f32 {
        self.0.stats().trip
    }

    fn drop_player(&mut self, _player: u32, _news: &mut Vec<News>) -> Result<()> {
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        self.0.leave()
    }
}
