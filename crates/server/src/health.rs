//! `nodus-nx healthcheck`: prüft HTTP und Datenbank des laufenden Dienstes.
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    process::ExitCode,
    time::Duration,
};

pub fn check(port: u16) -> ExitCode {
    let t = Duration::from_secs(4);
    let ask = || -> std::io::Result<bool> {
        let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), t)?;
        s.set_read_timeout(Some(t))?;
        s.write_all(b"GET /api/v1/health HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
        let mut b = [0; 32];
        let n = s.read(&mut b)?;
        Ok(b[..n].starts_with(b"HTTP/1.") && b[8..n].starts_with(b" 200"))
    };
    match ask() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("Nodus.nx antwortet, aber nicht gesund");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("Nodus.nx antwortet nicht: {e}");
            ExitCode::FAILURE
        }
    }
}
