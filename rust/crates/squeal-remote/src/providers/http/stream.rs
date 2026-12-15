//! The outer stream can itself be TLS (an HTTPS proxy). Keep its buffered
//! plaintext and the underlying socket alive for the lifetime of the tunnel.
use super::super::proxy::{LocalError, local};
use std::{
    io::{self, Read, Write},
    net::{Shutdown, TcpStream, ToSocketAddrs},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub type TlsStream = rustls::StreamOwned<rustls::ClientConnection, Stream>;
pub enum Stream {
    Plain(TcpStream),
    Tls(Box<TlsStream>),
}
impl Stream {
    pub fn tcp(&self) -> &TcpStream {
        match self {
            Self::Plain(s) => s,
            Self::Tls(s) => s.sock.tcp(),
        }
    }
}
impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}
impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}

/// One wall-clock budget, even for a slow drip of response bytes.
pub(crate) struct Deadline<'a> {
    pub timeout: Duration,
    pub cancel: Option<&'a AtomicBool>,
    pub what: String,
    pub expired: String,
    pub start: Instant,
}
impl Deadline<'_> {
    fn remaining(&self) -> Result<Duration, LocalError> {
        if self.cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
            return Err(local(format!("{}: stopped", self.what)));
        }
        self.timeout
            .checked_sub(self.start.elapsed())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| local(self.expired.clone()))
    }
    fn tick(&self) -> Result<Duration, LocalError> {
        Ok(self.remaining()?.min(Duration::from_millis(20)))
    }
    pub fn dial(&self, host: &str, port: u16) -> Result<Stream, LocalError> {
        self.remaining()?;
        let host = host.trim_matches(['[', ']']).to_owned();
        let (tx, rx) = mpsc::channel();
        // A system resolver has no portable cancellation API. It can never
        // open a socket after our caller stopped waiting for its answer.
        thread::Builder::new().spawn(move || {
            let _ = tx.send((host, port).to_socket_addrs());
        })?;
        let addresses = loop {
            match rx.recv_timeout(self.tick()?) {
                Ok(v) => break v.map_err(|_| local("ENOTFOUND"))?,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(local("ENOTFOUND")),
                Err(_) => continue,
            }
        };
        let mut last = local("ENOTFOUND");
        for addr in addresses {
            let timeout = self.remaining()?;
            let (send, recv) = mpsc::channel();
            thread::Builder::new().spawn(move || {
                let _ = send.send(TcpStream::connect_timeout(&addr, timeout));
            })?;
            loop {
                match recv.recv_timeout(self.tick()?) {
                    Ok(Ok(s)) => {
                        self.remaining()?;
                        return Ok(Stream::Plain(s));
                    }
                    Ok(Err(e)) => {
                        last = e.into();
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        return Err(local("connection failed"));
                    }
                    Err(_) => continue,
                }
            }
        }
        Err(last)
    }
    pub fn run<T>(
        &self,
        socket: Stream,
        op: impl FnOnce(Stream) -> Result<T, LocalError>,
    ) -> Result<T, LocalError> {
        self.remaining()?;
        let tcp = socket.tcp().try_clone()?;
        thread::scope(|scope| {
            let (done, rx) = mpsc::channel();
            let watch = thread::Builder::new().spawn_scoped(scope, move || {
                while let Ok(tick) = self.tick() {
                    if !matches!(rx.recv_timeout(tick), Err(mpsc::RecvTimeoutError::Timeout)) {
                        return;
                    }
                }
                let _ = tcp.shutdown(Shutdown::Both);
            })?;
            let result = self.remaining().and_then(|_| op(socket));
            let _ = done.send(());
            watch.join().expect("socket watchdog");
            self.remaining()?;
            result
        })
    }
}
