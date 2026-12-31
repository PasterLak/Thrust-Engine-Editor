use serde_json::Value;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::Duration;
use thrust_core::{Error, Result};

pub use serde_json::{Map, json};

pub const ADDRESS: &str = "THRUST_EDITOR";
pub const TOKEN: &str = "THRUST_EDITOR_TOKEN";
const LARGEST: usize = 256 << 20;
const SHORT: usize = 4096;
const PORTION: usize = 256 << 10;
const GREETING: Duration = Duration::from_secs(5);
const VERSION: u64 = 1;
const TEXT: u8 = 0;
const PICTURE: u8 = 1;

pub type View = [f32; 7];

#[derive(Clone, PartialEq, Debug)]
pub struct Picture {
    pub size: [u32; 2],
    pub view: View,
    pub rgba: Vec<u8>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Message {
    Text(Value),
    Picture(Picture),
}

pub fn write(out: &mut impl Write, message: &Message) -> io::Result<()> {
    match message {
        Message::Text(value) => {
            let text = value.to_string();
            out.write_all(&(text.len() as u32).to_le_bytes())?;
            out.write_all(&[TEXT])?;
            out.write_all(text.as_bytes())
        }
        Message::Picture(picture) => {
            out.write_all(&(picture.rgba.len() as u32 + 36).to_le_bytes())?;
            out.write_all(&[PICTURE])?;
            for side in picture.size {
                out.write_all(&side.to_le_bytes())?;
            }
            for value in picture.view {
                out.write_all(&value.to_le_bytes())?;
            }
            picture
                .rgba
                .chunks(PORTION)
                .try_for_each(|portion| out.write_all(portion))
        }
    }
}

fn damaged(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

pub fn read(input: &mut impl Read, spare: &mut Vec<Vec<u8>>) -> io::Result<Message> {
    let mut head = [0; 5];
    input.read_exact(&mut head)?;
    let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if length > LARGEST {
        return Err(damaged("the message is too long"));
    }
    if head[4] == TEXT {
        let mut text = vec![0; length];
        input.read_exact(&mut text)?;
        return serde_json::from_slice(&text)
            .map(Message::Text)
            .map_err(|error| damaged(&error.to_string()));
    }
    let mut words = [[0; 4]; 9];
    for word in &mut words {
        input.read_exact(word)?;
    }
    let size = [u32::from_le_bytes(words[0]), u32::from_le_bytes(words[1])];
    let bytes = length
        .checked_sub(36)
        .ok_or_else(|| damaged("the picture is too short"))?;
    let wanted = u64::from(size[0]) * u64::from(size[1]);
    if wanted.checked_mul(4) != Some(bytes as u64) {
        return Err(damaged("the picture has another size"));
    }
    let mut rgba = spare.pop().unwrap_or_default();
    rgba.resize(bytes, 0);
    for portion in rgba.chunks_mut(PORTION) {
        input.read_exact(portion)?;
    }
    let view = std::array::from_fn(|index| f32::from_le_bytes(words[index + 2]));
    Ok(Message::Picture(Picture { size, view, rgba }))
}

pub type Making = Box<dyn FnOnce() -> Value + Send>;

enum Parcel {
    Ready(Message),
    Later(Making),
}

#[derive(Clone)]
pub struct Voice(Sender<Parcel>);

impl Voice {
    pub fn say(&self, value: Value) -> bool {
        self.0.send(Parcel::Ready(Message::Text(value))).is_ok()
    }
}

pub struct Link {
    pub incoming: Receiver<Message>,
    outgoing: Sender<Parcel>,
    recycle: Sender<Vec<u8>>,
    written: Receiver<Vec<u8>>,
    stream: TcpStream,
}

impl Link {
    pub fn new(stream: TcpStream) -> Result<Self> {
        let wrap = || Error::wrap::<io::Error>("wire.open", "connection");
        stream.set_nodelay(true).map_err(wrap())?;
        let reader = stream.try_clone().map_err(wrap())?;
        let writer = stream.try_clone().map_err(wrap())?;
        let (deliver, incoming) = channel();
        let (outgoing, pending) = channel::<Parcel>();
        let (recycle, spare) = channel::<Vec<u8>>();
        let (hand_back, written) = channel::<Vec<u8>>();
        let spawn = |name: &str, work: Box<dyn FnOnce() + Send>| {
            thread::Builder::new()
                .name(name.into())
                .spawn(work)
                .map_err(wrap())
        };
        spawn(
            "wire-read",
            Box::new(move || {
                let mut input = BufReader::with_capacity(PORTION, reader);
                let mut buffers = Vec::new();
                while let Ok(message) = read(&mut input, &mut buffers) {
                    if deliver.send(message).is_err() {
                        break;
                    }
                    buffers.extend(spare.try_iter());
                    buffers.truncate(3);
                }
            }),
        )?;
        spawn(
            "wire-write",
            Box::new(move || {
                let mut out = BufWriter::with_capacity(1 << 16, writer);
                loop {
                    let message = match pending.try_recv() {
                        Ok(message) => message,
                        Err(TryRecvError::Disconnected) => break,
                        Err(TryRecvError::Empty) => {
                            if out.flush().is_err() {
                                break;
                            }
                            let Ok(message) = pending.recv() else { break };
                            message
                        }
                    };
                    let message = match message {
                        Parcel::Ready(message) => message,
                        Parcel::Later(making) => Message::Text(making()),
                    };
                    if write(&mut out, &message).is_err() {
                        break;
                    }
                    if let Message::Picture(picture) = message {
                        let _ = hand_back.send(picture.rgba);
                    }
                }
            }),
        )?;
        Ok(Self {
            incoming,
            outgoing,
            recycle,
            written,
            stream,
        })
    }

    pub fn connect(address: &str, token: &str) -> Result<Self> {
        let stream = TcpStream::connect(address).map_err(Error::wrap("wire.connect", address))?;
        let link = Self::new(stream)?;
        link.say(json!({ "token": token, "version": VERSION }));
        Ok(link)
    }

    pub fn say(&self, value: Value) {
        let _ = self.outgoing.send(Parcel::Ready(Message::Text(value)));
    }

    pub fn say_later(&self, making: Making) {
        let _ = self.outgoing.send(Parcel::Later(making));
    }

    pub fn voice(&self) -> Voice {
        Voice(self.outgoing.clone())
    }

    pub fn meet(mut stream: TcpStream, token: &str) -> Result<Self> {
        let wrap = || Error::wrap::<io::Error>("wire.meet", "connection");
        stream.set_read_timeout(Some(GREETING)).map_err(wrap())?;
        let mut head = [0; 5];
        stream.read_exact(&mut head).map_err(wrap())?;
        let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        if head[4] != TEXT || length > SHORT {
            return Err(Error::new("wire.meet", "the first message is not a greeting"));
        }
        let mut bytes = vec![0; length];
        stream.read_exact(&mut bytes).map_err(wrap())?;
        let hello: Value = serde_json::from_slice(&bytes).map_err(Error::wrap("wire.meet", "greeting"))?;
        if text(&hello, "token") != token {
            return Err(Error::new("wire.meet", "the token is wrong"));
        }
        if number(&hello, "version") as u64 != VERSION {
            return Err(Error::new(
                "wire.version",
                "the game was built for another editor, build it again",
            ));
        }
        stream.set_read_timeout(None).map_err(wrap())?;
        Self::new(stream)
    }

    pub fn show(&self, picture: Picture) {
        let _ = self.outgoing.send(Parcel::Ready(Message::Picture(picture)));
    }

    pub fn spare(&self) -> Option<Vec<u8>> {
        self.written.try_iter().last()
    }

    pub fn give_back(&self, buffer: Vec<u8>) {
        let _ = self.recycle.send(buffer);
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Read);
    }
}

pub fn listen() -> Result<(TcpListener, SocketAddr)> {
    let wrap = || Error::wrap::<io::Error>("wire.listen", "local port");
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(wrap())?;
    let address = listener.local_addr().map_err(wrap())?;
    Ok((listener, address))
}

pub fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

pub fn number(value: &Value, name: &str) -> f64 {
    value.get(name).and_then(Value::as_f64).unwrap_or_default()
}

pub fn numbers<const N: usize>(value: Option<&Value>) -> Option<[f32; N]> {
    let items = value?.as_array().filter(|items| items.len() == N)?;
    let mut out = [0.0; N];
    for (slot, item) in out.iter_mut().zip(items) {
        *slot = item.as_f64()? as f32;
    }
    Some(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_arrives_whole_and_in_order() {
        let (listener, address) = listen().unwrap();
        let sender = Link::connect(&address.to_string(), "secret").unwrap();
        let receiver = Link::new(listener.accept().unwrap().0).unwrap();
        (0..20_000).for_each(|number| sender.say(json!({ "number": number })));
        let next = || {
            receiver
                .incoming
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap()
        };
        assert!(matches!(next(), Message::Text(hello) if text(&hello, "token") == "secret"));
        for expected in 0..20_000 {
            assert!(matches!(next(), Message::Text(value) if number(&value, "number") as u32 == expected));
        }
    }

    #[test]
    fn only_the_right_greeting_opens_a_link() {
        let (listener, address) = listen().unwrap();
        let address = address.to_string();
        let good = Link::connect(&address, "secret").unwrap();
        let met = Link::meet(listener.accept().unwrap().0, "secret").unwrap();
        good.voice().say(json!({ "number": 7 }));
        let next = met.incoming.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(matches!(next, Message::Text(value) if number(&value, "number") as u32 == 7));
        let _bad = Link::connect(&address, "guess").unwrap();
        assert!(Link::meet(listener.accept().unwrap().0, "secret").is_err());
        let mut long = TcpStream::connect(&address).unwrap();
        long.write_all(&[0, 0, 0, 8, TEXT]).unwrap();
        assert!(Link::meet(listener.accept().unwrap().0, "secret").is_err());
    }

    #[test]
    fn messages_survive_the_way_and_bad_sizes_are_refused() {
        let picture = Message::Picture(Picture {
            size: [2, 1],
            view: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
            rgba: vec![1, 2, 3, 4, 5, 6, 7, 8],
        });
        let text = Message::Text(json!({ "do": "scene", "name": "Мост" }));
        let mut bytes = Vec::new();
        write(&mut bytes, &picture).unwrap();
        write(&mut bytes, &text).unwrap();
        let mut input = bytes.as_slice();
        assert_eq!(read(&mut input, &mut Vec::new()).unwrap(), picture);
        assert_eq!(read(&mut input, &mut Vec::new()).unwrap(), text);
        bytes[5] = 9;
        assert!(read(&mut bytes.as_slice(), &mut Vec::new()).is_err());
        assert!(read(&mut [255u8; 5].as_slice(), &mut Vec::new()).is_err());
    }
}
