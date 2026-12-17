//! Host API 1.6 `net`: a mod talks to other players' games on the player's
//! own network (the LAN) with UDP packets. Only addresses of a local network
//! are reached or heard: private ranges, link-local, loopback and broadcast.
//! Nothing on the internet is, so a mod cannot reach a server or report on
//! the player. [rewrite design: the original has no mods]

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};

/// Sockets one mod may hold.
pub const SOCKETS: usize = 4;
/// The largest packet sent or received.
pub const PACKET: usize = 8192;
/// Packets one mod may send in a tick.
pub const SENDS_PER_TICK: u32 = 64;
/// Bytes of an address as the mod sees it: four octets and the port (LE).
pub const ADDR_BYTES: usize = 6;

/// Whether `ip` is on a local network: the ones a LAN game may use.
pub fn local(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_broadcast() || {
        // A private network's own broadcast (192.168.1.255).
        let o = ip.octets();
        o[3] == 255 && Ipv4Addr::new(o[0], o[1], o[2], 0).is_private()
    }
}

pub fn encode(a: SocketAddrV4) -> [u8; ADDR_BYTES] {
    let o = a.ip().octets();
    let p = a.port().to_le_bytes();
    [o[0], o[1], o[2], o[3], p[0], p[1]]
}

pub fn decode(b: &[u8]) -> Option<SocketAddrV4> {
    let b: [u8; ADDR_BYTES] = b.get(..ADDR_BYTES)?.try_into().ok()?;
    Some(SocketAddrV4::new(
        Ipv4Addr::new(b[0], b[1], b[2], b[3]),
        u16::from_le_bytes([b[4], b[5]]),
    ))
}

/// This PC's address on its network: the one its route to the outside
/// leaves from (a UDP connect sends nothing). None when that is not a
/// local network's.
pub fn local_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(8, 8, 8, 8), 9)).ok()?;
    match s.local_addr().ok()? {
        std::net::SocketAddr::V4(a) if local(*a.ip()) && !a.ip().is_unspecified() => Some(*a.ip()),
        _ => None,
    }
}

/// A mod's sockets.
#[derive(Default)]
pub struct Sockets {
    open: Vec<Option<UdpSocket>>,
    /// Packets sent in this tick of the mod's.
    sent: u32,
}

impl Sockets {
    /// A socket on `port` (0: any free one), every interface, broadcast
    /// allowed, never blocking. Its handle, or None (all in use, or the
    /// port taken).
    pub fn open(&mut self, port: u16) -> Result<usize, std::io::Error> {
        let free = match self.open.iter().position(Option::is_none) {
            Some(i) => i,
            None if self.open.len() < SOCKETS => {
                self.open.push(None);
                self.open.len() - 1
            }
            None => return Err(std::io::ErrorKind::OutOfMemory.into()),
        };
        let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        s.set_nonblocking(true)?;
        s.set_broadcast(true)?;
        self.open[free] = Some(s);
        Ok(free)
    }

    fn get(&self, handle: i32) -> Option<&UdpSocket> {
        self.open.get(usize::try_from(handle).ok()?)?.as_ref()
    }

    pub fn port(&self, handle: i32) -> Option<u16> {
        self.get(handle)?.local_addr().ok().map(|a| a.port())
    }

    pub fn close(&mut self, handle: i32) {
        if let Some(s) = usize::try_from(handle)
            .ok()
            .and_then(|i| self.open.get_mut(i))
        {
            *s = None;
        }
    }

    /// A new tick of the mod's: its sends count from 0. (The game's own tick
    /// stands still while a screen loads, when the mod still ticks.)
    pub fn begin_tick(&mut self) {
        self.sent = 0;
    }

    /// Sends `data` to `to`. Bytes sent; Err(None) for a
    /// refused send (no such socket, not a local address, too many this
    /// tick).
    pub fn send(
        &mut self,
        handle: i32,
        to: SocketAddrV4,
        data: &[u8],
    ) -> Result<usize, Option<std::io::Error>> {
        if !local(*to.ip()) || to.port() == 0 || data.len() > PACKET {
            return Err(None);
        }
        if self.sent >= SENDS_PER_TICK {
            return Err(None);
        }
        self.get(handle).ok_or(None)?;
        self.sent += 1;
        let s = self.get(handle).ok_or(None)?;
        s.send_to(data, to).map_err(Some)
    }

    /// The next packet from a local address: its length and sender. Ok(None)
    /// when none waits. Packets from elsewhere are dropped.
    pub fn recv(
        &self,
        handle: i32,
        out: &mut [u8],
    ) -> Result<Option<(usize, SocketAddrV4)>, Option<std::io::Error>> {
        let s = self.get(handle).ok_or(None)?;
        loop {
            match s.recv_from(out) {
                Ok((n, std::net::SocketAddr::V4(from))) if local(*from.ip()) => {
                    return Ok(Some((n, from)));
                }
                Ok(_) => continue,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(None),
                // Windows reports an earlier send's unreachable port on the
                // next receive: not this packet's problem.
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => continue,
                Err(e) => return Err(Some(e)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_networks() {
        for ip in [
            "192.168.1.20",
            "10.0.0.5",
            "172.20.3.4",
            "127.0.0.1",
            "169.254.9.9",
            "255.255.255.255",
            "192.168.1.255",
        ] {
            assert!(local(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "1.1.1.1", "172.32.0.1", "100.64.0.1"] {
            assert!(!local(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn loopback_round_trip() {
        let mut s = Sockets::default();
        let a = s.open(0).unwrap();
        let b = s.open(0).unwrap();
        let to = SocketAddrV4::new(Ipv4Addr::LOCALHOST, s.port(b as i32).unwrap());
        assert_eq!(s.send(a as i32, to, b"hello").unwrap(), 5);
        // A non-local address is refused before anything is sent.
        let far = SocketAddrV4::new(Ipv4Addr::new(8, 8, 8, 8), 47620);
        assert!(matches!(s.send(a as i32, far, b"x"), Err(None)));
        // The sends of one tick of the mod's are counted; the next starts
        // again.
        for _ in 1..SENDS_PER_TICK {
            s.send(a as i32, to, b"x").unwrap();
        }
        assert!(matches!(s.send(a as i32, to, b"x"), Err(None)));
        s.begin_tick();
        assert!(s.send(a as i32, to, b"x").is_ok());
        let mut buf = [0u8; 64];
        let mut got = None;
        for _ in 0..200 {
            if let Some(r) = s.recv(b as i32, &mut buf).unwrap() {
                got = Some(r);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let (n, from) = got.expect("the packet arrived");
        assert_eq!(&buf[..n], b"hello");
        assert_eq!(from.port(), s.port(a as i32).unwrap());
        assert_eq!(decode(&encode(from)), Some(from));
    }
}
