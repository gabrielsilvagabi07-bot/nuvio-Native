use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub struct Download {
    _cancel: Sender<()>,
    pub ready: Receiver<String>,
}

pub fn start() -> io::Result<Download> {
    let (send, ready) = mpsc::channel();
    let (cancel, stop) = mpsc::channel();
    std::thread::Builder::new()
        .name("log-download".into())
        .spawn(move || {
            let _ = serve(send, stop);
        })?;
    Ok(Download {
        _cancel: cancel,
        ready,
    })
}

fn snapshot() -> io::Result<Vec<u8>> {
    use plx_base::eventlog::scrub::{scrub, Scrubbed};
    let mut data = Vec::new();
    for (name, path, limit) in [
        ("Events", plx_base::eventlog::events_log(), 512 * 1024),
        ("Playback", super::path(), 2 * 1024 * 1024),
    ] {
        let Ok(mut file) = super::open_owned_log(&path) else {
            continue;
        };
        let len = file.metadata()?.len();
        if len == 0 {
            continue;
        }
        file.seek(SeekFrom::Start(len.saturating_sub(limit)))?;
        let mut bytes = Vec::new();
        file.take(limit).read_to_end(&mut bytes)?;
        writeln!(data, "Nuvio Native - {name}")?;
        for line in String::from_utf8_lossy(&bytes)
            .lines()
            .skip(usize::from(len > limit))
        {
            if let Scrubbed::Keep(clean) = scrub(line) {
                for word in clean.split_whitespace() {
                    if word.contains("://") || word.contains("/live/") || word.contains("/movie/") {
                        data.extend_from_slice(b"[URL] ");
                    } else {
                        data.extend_from_slice(word.as_bytes());
                        data.push(b' ');
                    }
                }
                data.push(b'\n');
            }
        }
    }
    if data.is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(data)
}

fn serve(send: Sender<String>, stop: Receiver<()>) -> io::Result<()> {
    // UDP connect selects the outgoing interface without sending a packet.
    let route = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    route.connect("192.0.2.1:80")?;
    let std::net::IpAddr::V4(ip) = route.local_addr()?.ip() else {
        return Ok(());
    };
    if !ip.is_private() && !ip.is_link_local() {
        return Ok(());
    }
    let listener = TcpListener::bind((ip, 0))?;
    listener.set_nonblocking(true)?;
    let mut nonce = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut nonce)?;
    let path = format!("/{:032x}/nuvio.log", u128::from_be_bytes(nonce));
    let data = snapshot()?;
    let url = format!("http://{}{path}", listener.local_addr()?);
    if send.send(url).is_err() {
        return Ok(());
    }
    let end = Instant::now() + Duration::from_secs(300);
    while Instant::now() < end
        && matches!(
            stop.recv_timeout(Duration::from_millis(80)),
            Err(RecvTimeoutError::Timeout)
        )
    {
        match listener.accept() {
            Ok((stream, peer)) => {
                if matches!(peer.ip(),std::net::IpAddr::V4(addr) if addr.is_private() || addr.is_link_local())
                {
                    let _ = respond(stream, &path, &data, &stop, end);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn respond(
    mut stream: TcpStream,
    path: &str,
    data: &[u8],
    stop: &Receiver<()>,
    end: Instant,
) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut buf = [0; 8192];
    let mut used = 0;
    let deadline = Instant::now() + Duration::from_secs(2);
    while !buf[..used].windows(4).any(|w| w == b"\r\n\r\n") {
        if Instant::now() >= deadline {
            return Ok(());
        }
        let n = stream.read(&mut buf[used..])?;
        if n == 0 {
            return Ok(());
        }
        used += n;
    }
    let request = String::from_utf8_lossy(&buf[..used]);
    let mut parts = request.split_whitespace();
    let method = parts.next();
    if !matches!(method, Some("GET" | "HEAD")) || parts.next() != Some(path) {
        return stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
    }
    if Instant::now() >= end || !matches!(stop.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        return Ok(());
    }
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"nuvio.log\"\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", data.len())?;
    if method == Some("GET") {
        stream.write_all(data)?;
    }
    Ok(())
}
