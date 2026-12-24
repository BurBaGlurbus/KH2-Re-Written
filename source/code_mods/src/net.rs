//! Host API 1.6 `net`: a mod talks to other players' games on the player's
//! own network (the LAN) with UDP packets. Only addresses of a local network
//! are reached or heard: private ranges, link-local, loopback and broadcast,
//! and from 1.21 those of a VPN this PC is on ([`Routes`]). Nothing on the
//! internet is, so a mod cannot reach a server or report on the player.
//! [rewrite design: the original has no mods]

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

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

/// The ranges VPNs give their PCs that are not private ones, each with its
/// length in bits and an address in it that any PC on that VPN has a way to:
/// Hamachi's, Radmin VPN's, Tailscale's. The first two are other people's
/// addresses on the internet, the third a carrier's own.
const VPNS: [(Ipv4Addr, u32, Ipv4Addr); 3] = [
    (
        Ipv4Addr::new(25, 0, 0, 0),
        8,
        Ipv4Addr::new(25, 255, 255, 254),
    ),
    (
        Ipv4Addr::new(26, 0, 0, 0),
        8,
        Ipv4Addr::new(26, 255, 255, 254),
    ),
    (
        Ipv4Addr::new(100, 64, 0, 0),
        10,
        Ipv4Addr::new(100, 100, 100, 100),
    ),
];
/// An address on the internet: its way is this PC's way out.
const OUTSIDE: Ipv4Addr = Ipv4Addr::new(8, 8, 8, 8);
/// How long the way to an address is remembered (a VPN that goes down leaves
/// its addresses to the internet), how many are, and how many are looked up in
/// a tick.
const ROUTE_KEPT: Duration = Duration::from_millis(250);
const ROUTES: usize = 32;
const ROUTES_A_TICK: u32 = 4;

/// Which of [`VPNS`] an address is of.
fn vpn(ip: Ipv4Addr) -> Option<usize> {
    let of = |net: Ipv4Addr, bits: u32| (u32::from(ip) ^ u32::from(net)) >> (32 - bits) == 0;
    VPNS.iter().position(|&(net, bits, _)| of(net, bits))
}

/// The address of this PC a packet to `to` would leave from (a UDP connect
/// sends nothing).
fn leaves_from(to: Ipv4Addr) -> Option<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.set_broadcast(true).ok()?;
    s.connect((to, 9)).ok()?;
    match s.local_addr().ok()? {
        SocketAddr::V4(a) if !a.ip().is_unspecified() => Some(*a.ip()),
        _ => None,
    }
}

/// The ways out of this PC, by which an address of a VPN's range is allowed:
/// only when a packet to it would leave from this PC's own address in that
/// range (it is on that VPN), and what goes to the internet is seen to leave
/// from another (its address there is not simply one of that range).
struct Routes {
    /// [`leaves_from`], or a test's own.
    ask: fn(Ipv4Addr) -> Option<Ipv4Addr>,
    known: Vec<(Ipv4Addr, Instant, Option<Ipv4Addr>)>,
    outside: Option<(Instant, Option<Ipv4Addr>)>,
    /// Looked up this tick.
    asked: u32,
}

impl Default for Routes {
    fn default() -> Self {
        Routes {
            ask: leaves_from,
            known: Vec::new(),
            outside: None,
            asked: 0,
        }
    }
}

impl Routes {
    fn route(&mut self, to: Ipv4Addr, now: Instant) -> Option<Ipv4Addr> {
        let fresh = |at: Instant| now.saturating_duration_since(at) < ROUTE_KEPT;
        if let Some(k) = self.known.iter().find(|k| k.0 == to && fresh(k.1)) {
            return k.2;
        }
        if self.asked >= ROUTES_A_TICK {
            return None;
        }
        self.asked += 1;
        let from = (self.ask)(to);
        self.known.retain(|k| k.0 != to);
        if self.known.len() >= ROUTES {
            self.known.remove(0);
        }
        self.known.push((to, now, from));
        from
    }

    /// Whether this PC is on the VPN `ip` is an address of.
    fn allows(&mut self, ip: Ipv4Addr, now: Instant) -> bool {
        let Some(range) = vpn(ip) else {
            return false;
        };
        if self.route(ip, now).and_then(vpn) != Some(range) {
            return false;
        }
        let outside = match self.outside {
            Some((at, from)) if now.saturating_duration_since(at) < ROUTE_KEPT => from,
            _ => {
                let from = (self.ask)(OUTSIDE);
                self.outside = Some((now, from));
                from
            }
        };
        outside.is_some_and(|ip| vpn(ip) != Some(range))
    }

    /// This PC's address on the first VPN it is on.
    fn vpn_ip(&mut self, now: Instant) -> Option<Ipv4Addr> {
        let on = VPNS.iter().find(|(.., there)| self.allows(*there, now))?;
        self.route(on.2, now)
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
    leaves_from(OUTSIDE).filter(|&ip| local(ip))
}

/// A mod's sockets.
#[derive(Default)]
pub struct Sockets {
    open: Vec<Option<UdpSocket>>,
    /// Packets sent in this tick of the mod's.
    sent: u32,
    routes: Routes,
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
        self.routes.asked = 0;
    }

    /// This PC's address on the VPN it is on, when it has one.
    pub fn vpn_ip(&mut self) -> Option<Ipv4Addr> {
        self.routes.vpn_ip(Instant::now())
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
        if to.port() == 0 || data.len() > PACKET || self.sent >= SENDS_PER_TICK {
            return Err(None);
        }
        self.get(handle).ok_or(None)?;
        let ip = *to.ip();
        if !local(ip) && !self.routes.allows(ip, Instant::now()) {
            return Err(None);
        }
        self.sent += 1;
        let s = self.get(handle).ok_or(None)?;
        s.send_to(data, to).map_err(Some)
    }

    /// The next packet from a local address: its length and sender. Ok(None)
    /// when none waits. Packets from elsewhere are dropped.
    pub fn recv(
        &mut self,
        handle: i32,
        out: &mut [u8],
    ) -> Result<Option<(usize, SocketAddrV4)>, Option<std::io::Error>> {
        let i = usize::try_from(handle).map_err(|_| None)?;
        let s = self.open.get(i).and_then(Option::as_ref).ok_or(None)?;
        let routes = &mut self.routes;
        let mut near = |ip: Ipv4Addr| local(ip) || routes.allows(ip, Instant::now());
        loop {
            match s.recv_from(out) {
                Ok((n, SocketAddr::V4(from))) if near(*from.ip()) => {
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

    const LAN: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 5);
    const RADMIN: Ipv4Addr = Ipv4Addr::new(26, 9, 9, 9);

    fn routes(ask: fn(Ipv4Addr) -> Option<Ipv4Addr>) -> Routes {
        Routes {
            ask,
            ..Routes::default()
        }
    }

    #[test]
    fn a_vpn_s_addresses_only_through_its_own_adapter() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let now = Instant::now();
        // On Radmin VPN: its range leaves by its adapter, the rest by the
        // network's.
        let on_radmin = |to: Ipv4Addr| Some(if to.octets()[0] == 26 { RADMIN } else { LAN });
        for (to, allowed) in [
            ("26.1.2.3", true),
            ("26.255.255.255", true),
            ("25.1.2.3", false),
            ("100.64.0.7", false),
            ("8.8.8.8", false),
            ("27.0.0.1", false),
        ] {
            assert_eq!(routes(on_radmin).allows(ip(to), now), allowed, "{to}");
        }
        assert_eq!(routes(on_radmin).vpn_ip(now), Some(RADMIN));
        // On no VPN: none of the ranges.
        let on_none = |_| Some(LAN);
        for to in ["26.1.2.3", "25.1.2.3", "100.100.1.1"] {
            assert!(!routes(on_none).allows(ip(to), now), "{to}");
        }
        assert_eq!(routes(on_none).vpn_ip(now), None);
        // One whose own internet address is of the range, or a carrier's: what
        // goes there goes to the internet.
        let outside_too = |_| Some(RADMIN);
        assert!(!routes(outside_too).allows(ip("26.1.2.3"), now));
        assert_eq!(routes(outside_too).vpn_ip(now), None);
        // The adapter of another VPN is not the way.
        let crossed = |to: Ipv4Addr| Some(if to == OUTSIDE { LAN } else { RADMIN });
        assert!(!routes(crossed).allows(ip("100.64.0.7"), now));
        assert!(!routes(crossed).allows(ip("100.128.0.1"), now));
        // Not known what goes to the internet: it may be this very way.
        let unknown = |to: Ipv4Addr| (to != OUTSIDE).then_some(RADMIN);
        assert!(!routes(unknown).allows(ip("26.1.2.3"), now));
        // No way at all.
        assert!(!routes(|_| None).allows(ip("26.1.2.3"), now));
    }

    #[test]
    fn the_ways_are_remembered_a_while_and_few_are_asked_in_a_tick() {
        thread_local!(static ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let mut r = routes(|to| {
            ASKED.set(ASKED.get() + 1);
            Some(if to == OUTSIDE { LAN } else { RADMIN })
        });
        let at = |n: u8| Ipv4Addr::new(26, 0, 0, n);
        let now = Instant::now();
        // (Its way and the way outside.)
        assert!(r.allows(at(1), now) && r.allows(at(1), now + ROUTE_KEPT / 2));
        assert_eq!(ASKED.get(), 2);
        assert!(r.allows(at(1), now + ROUTE_KEPT));
        assert_eq!(ASKED.get(), 4, "asked again: the VPN may be off by now");
        // Many made-up addresses cost little, and none is let through unasked.
        r.asked = 0;
        let let_in = (10..60).filter(|&n| r.allows(at(n), now)).count();
        assert_eq!(let_in, ROUTES_A_TICK as usize);
        r.asked = 0;
        assert!(r.allows(at(200), now));
        for n in 0..100 {
            r.asked = 0;
            r.allows(at(n), now);
        }
        assert!(r.known.len() <= ROUTES);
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
