//! Adressen und Netze. Gerechnet wird in 128 Bit, IPv4 liegt als 32-Bit-Zahl darin.
use serde::{Serialize, Serializer};
use std::{fmt, net::IpAddr, str::FromStr};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Cidr {
    v4: bool,
    net: u128,
    prefix: u8,
}

pub fn to_num(ip: IpAddr) -> u128 {
    match ip {
        IpAddr::V4(a) => u32::from(a).into(),
        IpAddr::V6(a) => a.into(),
    }
}

pub fn from_num(v4: bool, n: u128) -> IpAddr {
    if v4 { IpAddr::V4((n as u32).into()) } else { IpAddr::V6(n.into()) }
}

/// 16 Byte für die Datenbank, IPv4 eingebettet.
pub fn to_bytes(ip: IpAddr) -> [u8; 16] {
    match ip {
        IpAddr::V4(a) => a.to_ipv6_mapped().octets(),
        IpAddr::V6(a) => a.octets(),
    }
}

pub fn from_bytes(b: &[u8]) -> Option<IpAddr> {
    let a: [u8; 16] = b.try_into().ok()?;
    Some(IpAddr::from(a).to_canonical())
}

/// Sortierschlüssel: IPv4 vor IPv6, sonst nach Wert.
pub fn order(ip: IpAddr) -> (bool, u128) {
    (ip.is_ipv6(), to_num(ip))
}

pub fn parse_ip(s: &str) -> Result<IpAddr, &'static str> {
    let ip: IpAddr = s.trim().parse().map_err(|_| "Das ist keine gültige IP-Adresse.")?;
    Ok(ip.to_canonical())
}

impl Cidr {
    pub fn new(ip: IpAddr, prefix: u8) -> Option<Self> {
        let v4 = ip.is_ipv4();
        let max = if v4 { 32 } else { 128 };
        if prefix > max {
            return None;
        }
        let net = to_num(ip) & mask(max, prefix);
        Some(Self { v4, net, prefix })
    }
    pub fn is_v4(&self) -> bool {
        self.v4
    }
    pub fn prefix(&self) -> u8 {
        self.prefix
    }
    fn bits(&self) -> u8 {
        if self.v4 { 32 } else { 128 }
    }
    pub fn first(&self) -> u128 {
        self.net
    }
    pub fn last(&self) -> u128 {
        self.net | !mask(self.bits(), self.prefix) & mask_all(self.bits())
    }
    /// Anzahl der Adressen, `None` bei mehr als 2^64.
    pub fn size(&self) -> Option<u64> {
        let host = self.bits() - self.prefix;
        (host < 64).then(|| 1u64 << host)
    }
    pub fn contains(&self, ip: IpAddr) -> bool {
        ip.is_ipv4() == self.v4 && (self.first()..=self.last()).contains(&to_num(ip))
    }
    pub fn overlaps(&self, o: &Cidr) -> bool {
        self.v4 == o.v4 && self.first() <= o.last() && o.first() <= self.last()
    }
    pub fn network(&self) -> IpAddr {
        from_num(self.v4, self.net)
    }
    /// Karte nur für IPv4 bis /22.
    pub fn has_map(&self) -> bool {
        self.v4 && self.prefix >= 22
    }
    /// Netz- und Broadcast-Adresse, entfällt bei /31, /32 und IPv6.
    pub fn is_edge(&self, n: u128) -> bool {
        self.v4 && self.prefix < 31 && (n == self.first() || n == self.last())
    }
}

fn mask_all(bits: u8) -> u128 {
    if bits == 128 { u128::MAX } else { (1u128 << bits) - 1 }
}

fn mask(bits: u8, prefix: u8) -> u128 {
    if prefix == 0 {
        return 0;
    }
    let host = bits - prefix;
    mask_all(bits) >> host << host
}

impl FromStr for Cidr {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        const MSG: &str = "Ein Netz hat die Form 10.77.10.0/24 oder 2001:db8:77::/64.";
        let (a, p) = s.trim().split_once('/').ok_or(MSG)?;
        let ip = a.trim().parse().map_err(|_| MSG)?;
        Cidr::new(ip, p.trim().parse().map_err(|_| MSG)?).ok_or(MSG)
    }
}

impl fmt::Display for Cidr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.network(), self.prefix)
    }
}

impl Serialize for Cidr {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Cidr {
        s.parse().unwrap()
    }

    #[test]
    fn v4() {
        assert_eq!(c("10.77.10.33/24").to_string(), "10.77.10.0/24");
        assert_eq!(c("10.77.10.0/24").size(), Some(256));
        assert!(c("10.77.10.0/24").contains("10.77.10.255".parse().unwrap()));
        assert!(!c("10.77.10.0/24").contains("10.77.11.0".parse().unwrap()));
        assert!(c("0.0.0.0/0").contains("10.77.0.1".parse().unwrap()));
        assert!(c("10.77.0.0/22").has_map() && !c("10.77.0.0/21").has_map());
    }

    #[test]
    fn edges() {
        let n = c("10.77.10.0/24");
        assert!(n.is_edge(n.first()) && n.is_edge(n.last()) && !n.is_edge(n.first() + 1));
        for s in ["10.77.10.0/31", "10.77.10.1/32", "2001:db8:77::/64"] {
            assert!(!c(s).is_edge(c(s).first()), "{s}");
        }
        assert_eq!(c("10.77.10.1/32").size(), Some(1));
    }

    #[test]
    fn v6() {
        let n = c("2001:db8:77::5/64");
        assert_eq!(n.to_string(), "2001:db8:77::/64");
        assert!(n.contains("2001:db8:77::ffff".parse().unwrap()));
        assert!(!n.contains("10.77.0.1".parse().unwrap()));
        assert_eq!(n.size(), None);
        assert_eq!(c("::/0").last(), u128::MAX);
    }

    #[test]
    fn bad() {
        for s in ["10.77.10.0", "10.77.10.0/33", "x/24", "2001:db8::/129", ""] {
            assert!(s.parse::<Cidr>().is_err(), "{s}");
        }
    }

    #[test]
    fn bytes() {
        for s in ["10.77.10.1", "2001:db8:77::1"] {
            let ip: IpAddr = s.parse().unwrap();
            assert_eq!(from_bytes(&to_bytes(ip)), Some(ip));
        }
        assert_eq!(parse_ip("::ffff:10.77.10.1").unwrap().to_string(), "10.77.10.1");
    }

    #[test]
    fn overlap() {
        assert!(c("10.77.0.0/16").overlaps(&c("10.77.10.0/24")));
        assert!(!c("10.77.11.0/24").overlaps(&c("10.77.10.0/24")));
    }
}
