//! The hidden SSH ProxyCommand. stdout is a binary stream, never a diagnostic.
use squeal_remote::providers::{
    agent37::{
        TUNNEL_FAILED, TUNNEL_HOST_TEMPLATE, TunnelOptions, run_tunnel, tunnel_host,
        valid_instance_id,
    },
    proxy::{LocalError, ProxyChoice, clean_proxy_url},
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs::File,
    io,
    os::fd::{AsFd, AsRawFd},
    sync::atomic::AtomicBool,
};

const USAGE: &str = "usage: squeal remote-tunnel agent37 <instance-id> [--api-key-env <NAME>] [--host <host>] [--port <port>] [--proxy <url> | --proxy-env <NAME> | --no-proxy]";

fn env_name(s: &str) -> bool {
    !s.is_empty()
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn port(value: &str) -> Option<u16> {
    let value = value.trim();
    for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
        if let Some(n) = value.to_ascii_lowercase().strip_prefix(prefix) {
            return u16::from_str_radix(n, radix)
                .ok()
                .filter(|n| *n != 0 && !value.contains('+'));
        }
    }
    let n: f64 = value.parse().ok()?;
    (n.fract() == 0. && (1.0..=65535.).contains(&n)).then_some(n as u16)
}

fn parse(args: &[String]) -> Option<TunnelOptions> {
    let [provider, id, flags @ ..] = args else {
        return None;
    };
    if provider != "agent37" || !valid_instance_id(id) {
        return None;
    }
    let mut o = TunnelOptions::new(tunnel_host(TUNNEL_HOST_TEMPLATE, id));
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        let proxy_allowed = o.proxy == ProxyChoice::Environment;
        if flag == "--no-proxy" && proxy_allowed {
            o.proxy = ProxyChoice::Direct;
            continue;
        }
        let s = flags.next()?;
        match flag.as_str() {
            "--api-key-env" if env_name(s) => o.key_env.clone_from(s),
            "--host"
                if !s.is_empty()
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.')) =>
            {
                o.host.clone_from(s)
            }
            "--port" => o.port = port(s)?,
            "--proxy" if proxy_allowed && clean_proxy_url(s) => {
                o.proxy = ProxyChoice::Literal(s.clone())
            }
            "--proxy-env" if proxy_allowed && env_name(s) => {
                o.proxy = ProxyChoice::Variable(s.clone())
            }
            _ => return None,
        }
    }
    Some(o)
}

// A duplicate gives unbuffered reads/writes. Its file status flags are shared
// with the inherited description, so restore them even on early EOF or error.
struct Nonblocking(File, i32);
impl Nonblocking {
    #[allow(unsafe_code)]
    fn new(stream: impl AsFd) -> io::Result<Self> {
        let file = File::from(stream.as_fd().try_clone_to_owned()?);
        let fd = file.as_raw_fd();
        // SAFETY: file owns fd for both calls. F_GETFL takes no additional
        // argument and F_SETFL takes just the integer status flags.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(file, flags))
    }
}
impl Drop for Nonblocking {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: the same open file and original flags as in new().
        if unsafe { libc::fcntl(self.0.as_raw_fd(), libc::F_SETFL, self.1) } < 0 {
            eprintln!("squeal remote-tunnel: could not restore file status flags");
        }
    }
}

fn bridge(options: TunnelOptions) -> Result<Option<String>, LocalError> {
    let env = WorktreeEnv::new(
        std::env::current_dir()?,
        std::env::temp_dir(),
        squeal_presence::host::home_dir().into(),
        "/usr/bin/git".into(),
        None,
        std::env::vars_os().collect(),
    )?;
    let mut input = Nonblocking::new(io::stdin())?;
    let mut output = Nonblocking::new(io::stdout())?;
    run_tunnel(
        &options,
        &env,
        &mut input.0,
        &mut output.0,
        &AtomicBool::new(false),
    )
}

pub fn run(args: &[String]) -> u8 {
    let Some(options) = parse(args) else {
        eprintln!("{USAGE}");
        return 2;
    };
    let (code, message) = match bridge(options) {
        Ok(note) => (0, note),
        Err(error) => (TUNNEL_FAILED, Some(error.to_string())),
    };
    if let Some(message) = message {
        eprintln!("squeal remote-tunnel: {message}");
    }
    code
}
