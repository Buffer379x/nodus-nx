use crate::Diagnosis;
use nodus_core::Cidr;
use std::net::{IpAddr, SocketAddr};

/// Wohin Nodus.nx Verbindungen aufbauen darf.
#[derive(Clone, Debug, Default)]
pub struct Policy {
    extra: Vec<Cidr>,
    loopback: bool,
}

impl Policy {
    pub fn new(extra: Vec<Cidr>) -> Self {
        Self { extra, loopback: false }
    }
    #[cfg(any(test, feature = "testing"))]
    pub fn with_loopback() -> Self {
        Self { extra: vec![], loopback: true }
    }

    pub fn allows(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();
        if ip.is_loopback() {
            return self.loopback;
        }
        let in_net = |list: &[&str]| list.iter().any(|c| c.parse::<Cidr>().is_ok_and(|c| c.contains(ip)));
        // Nie erlaubt, auch nicht über die Liste. fd00:ec2::254 ist eine Metadatenadresse.
        const NEVER: [&str; 8] = ["0.0.0.0/8", "169.254.0.0/16", "224.0.0.0/4", "240.0.0.0/4", "::/128", "fe80::/10", "ff00::/8", "fd00:ec2::254/128"];
        const PRIVATE: [&str; 4] = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fc00::/7"];
        !in_net(&NEVER) && (in_net(&PRIVATE) || self.extra.iter().any(|c| c.contains(ip)))
    }

    /// Löst einmal auf. Ist eine der Adressen nicht erlaubt, gilt das Ziel als gesperrt.
    pub async fn resolve(&self, host: &str, port: u16) -> Result<SocketAddr, Diagnosis> {
        let list: Vec<SocketAddr> = match host.parse::<IpAddr>() {
            Ok(ip) => vec![(ip, port).into()],
            Err(_) => tokio::net::lookup_host((host, port)).await.map_err(|_| Diagnosis::Dns)?.collect(),
        };
        let first = *list.iter().find(|a| a.is_ipv4()).or(list.first()).ok_or(Diagnosis::Dns)?;
        match list.iter().find(|a| !self.allows(a.ip())) {
            Some(bad) => Err(Diagnosis::Blocked(bad.ip().to_string())),
            None => Ok(first),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_private_targets() {
        let p = Policy::new(vec!["100.64.0.0/10".parse().unwrap(), "169.254.0.0/16".parse().unwrap()]);
        for ok in ["10.77.0.1", "172.16.0.1", "192.168.1.1", "fd77::1", "100.64.0.9", "::ffff:10.77.0.1"] {
            assert!(p.allows(ok.parse().unwrap()), "{ok}");
        }
        for bad in ["127.0.0.1", "::1", "169.254.169.254", "fe80::1", "224.0.0.1", "255.255.255.255", "0.0.0.0", "::", "192.0.2.1", "2001:db8::1", "172.32.0.1", "fd00:ec2::254", "::ffff:169.254.169.254", "::ffff:127.0.0.1"] {
            assert!(!p.allows(bad.parse().unwrap()), "{bad}");
        }
        assert_eq!(p.resolve("127.0.0.1", 80).await, Err(Diagnosis::Blocked("127.0.0.1".into())));
        assert_eq!(p.resolve("localhost", 80).await.unwrap_err().code(), "blocked");
    }
}
