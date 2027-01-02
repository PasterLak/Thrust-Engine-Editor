use super::lines::{Hosting, Joined, Wire};
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use thrust_core::{Error, Result};
use thrust_net::{Guest, GuestDesc, Host, HostDesc, LanBeacon, LanSearch, Reach, Sealed, Trust, UdpLink};

const FORMAT: u32 = 1;
const BESIDE: u16 = 10;

pub struct Game {
    protocol: u32,
    secret: [u8; 32],
    pub stays: bool,
}

fn hash(text: &str, seed: u64) -> u64 {
    let start = 0xcbf2_9ce4_8422_2325 ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mixed = text.bytes().fold(start, |now, byte| {
        (now ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    (mixed ^ (mixed >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9)
}

impl Game {
    pub fn new(title: &str) -> Self {
        let mut secret = [0; 32];
        for (place, part) in secret.chunks_mut(8).enumerate() {
            part.copy_from_slice(&hash(title, place as u64 + 1).to_le_bytes());
        }
        Self {
            protocol: hash(title, 99) as u32 ^ FORMAT,
            secret,
            stays: false,
        }
    }

    fn side(&self) -> Ipv4Addr {
        if self.stays {
            Ipv4Addr::LOCALHOST
        } else {
            Ipv4Addr::UNSPECIFIED
        }
    }

    fn reach(&self) -> Reach {
        if self.stays {
            Reach::ThisComputer
        } else {
            Reach::Network
        }
    }

    fn sealed(&self, link: UdpLink) -> Sealed<UdpLink> {
        Sealed::new(link, Trust::Circle { secret: self.secret })
    }

    pub fn host(&self, port: u16, seats: u32) -> Result<(Box<dyn Wire>, Option<LanBeacon>)> {
        let link = UdpLink::bind((self.side(), port))?;
        let desc = HostDesc {
            protocol: self.protocol,
            players: seats.clamp(2, 64) as u8 - 1,
            ..HostDesc::default()
        };
        let host = Host::new(self.sealed(link), desc)?;
        let first = port.saturating_add(BESIDE);
        let beacon = LanBeacon::new(first, self.protocol, port, &[], self.reach());
        Ok((Box::new(Hosting(host)), beacon.ok()))
    }

    pub fn join(&self, address: &str, port: u16) -> Result<Box<dyn Wire>> {
        let to = address_of(address, port)?;
        let link = UdpLink::bind((self.side(), 0))?;
        let desc = GuestDesc {
            protocol: self.protocol,
            ..GuestDesc::default()
        };
        Ok(Box::new(Joined(Guest::new(self.sealed(link), to, desc))))
    }

    pub fn search(&self, port: u16) -> Result<LanSearch> {
        LanSearch::new(port.saturating_add(BESIDE), self.protocol, self.reach())
    }
}

pub fn address_of(text: &str, port: u16) -> Result<SocketAddr> {
    let word = text.split_whitespace().next().unwrap_or_default();
    let all = if word.contains(':') {
        word.to_socket_addrs()
    } else {
        (word, port).to_socket_addrs()
    };
    let wrong = || Error::new("net.address", format!("`{word}` is not an address"));
    let mut all = all
        .ok()
        .filter(|_| !word.is_empty())
        .ok_or(())
        .map_err(|_| wrong())?;
    all.find(SocketAddr::is_ipv4).ok_or_else(wrong)
}

pub fn own_address() -> Option<String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read_as_people_write_them() {
        let read = |text| address_of(text, 7777).map(|own| own.to_string());
        assert_eq!(read("127.0.0.1").unwrap(), "127.0.0.1:7777");
        assert_eq!(read(" 10.0.0.2:99 Bob 1/4").unwrap(), "10.0.0.2:99");
        assert!(read("").is_err() && read("b:c:d").is_err());
        assert_ne!(Game::new("One").secret, Game::new("Two").secret);
    }
}
