// Local DSU/Cemuhook protocol, up to four pads. No hardware address is exposed.
use crate::pad::{Device, Frame};
use std::{
    io,
    net::{SocketAddr, UdpSocket},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
const MAC: [u8; 6] = [2, 0, 0, 0, 0, 1];
fn header(msg: u32, len: usize, bt: bool) -> Vec<u8> {
    let mut b = vec![0; len];
    b[..4].copy_from_slice(b"DSUS");
    b[4..6].copy_from_slice(&1001u16.to_le_bytes());
    b[6..8].copy_from_slice(&((len - 16) as u16).to_le_bytes());
    b[12..16].copy_from_slice(&std::process::id().to_le_bytes());
    b[16..20].copy_from_slice(&msg.to_le_bytes());
    if len >= 32 {
        b[21] = 2;
        b[22] = 2;
        b[23] = if bt { 2 } else { 1 };
        b[24..30].copy_from_slice(&MAC);
        b[30] = 0
    }
    b
}
fn seal(b: &mut [u8]) {
    b[8..12].fill(0);
    let h = crc32fast::hash(b);
    b[8..12].copy_from_slice(&h.to_le_bytes())
}
fn data(f: Frame, bt: bool, n: u32, us: u64, windows: bool) -> Vec<u8> {
    let mut b = header(0x100002, 100, bt);
    b[31] = 1;
    b[32..36].copy_from_slice(&n.to_le_bytes());
    let down = |i: u32| ((f.buttons >> i) & 1) as u8;
    for (j, key) in [8, 10, 11, 9].into_iter().enumerate() {
        b[36] |= down(key) << j
    }
    for i in 0..4 {
        let k = i * 2;
        let d = down(14 + k) | down(14 + ((k + 1) % 8)) | down(14 + ((k + 7) % 8));
        b[36] |= d << (4 + i);
        b[47 - i as usize] = 255 * d;
    }
    for (j, key) in [6, 7, 4, 5, 3, 2, 1, 0].into_iter().enumerate() {
        b[37] |= down(key) << j;
        b[55 - j] = 255 * down(key)
    }
    b[38] = down(12);
    b[39] = down(13);
    b[40..44].copy_from_slice(&[f.axis[0], 255 - f.axis[1], f.axis[2], 255 - f.axis[3]]);
    b[54] = f.trigger[1];
    b[55] = f.trigger[0];
    for (i, t) in f.touch.into_iter().enumerate() {
        if let Some((x, y)) = t {
            let j = 56 + i * 6;
            b[j] = 1;
            b[j + 1] = i as u8;
            b[j + 2..j + 4].copy_from_slice(&x.to_le_bytes());
            b[j + 4..j + 6].copy_from_slice(&y.to_le_bytes())
        }
    }
    if !f.basic {
        b[68..76].copy_from_slice(&us.to_le_bytes());
        for (i, j) in [3, 4, 5, 0, 1, 2].into_iter().enumerate() {
            let v = f.motion[j] as f32
                / if i < 3 {
                    if i == 2 {
                        -8192.
                    } else {
                        8192.
                    }
                } else {
                    16.
                };
            let v = if windows && matches!(i, 0 | 1 | 4 | 5) {
                -v
            } else {
                v
            };
            b[76 + i * 4..80 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    seal(&mut b);
    b
}
struct Server {
    sock: UdpSocket,
    clients: Vec<(SocketAddr, usize, Instant)>,
}
impl Server {
    fn new(port: u16) -> io::Result<Self> {
        let sock = UdpSocket::bind(("127.0.0.1", port))?;
        sock.set_nonblocking(true)?;
        Ok(Self {
            sock,
            clients: vec![],
        })
    }
    fn receive(&mut self, pads: &[bool], online: &[bool; 4]) {
        self.clients
            .retain(|(_, _, time)| time.elapsed() < Duration::from_secs(5));
        for _ in 0..16 {
            let mut buf = [0; 128];
            let Ok((n, addr)) = self.sock.recv_from(&mut buf) else {
                break;
            };
            if !addr.ip().is_loopback()
                || n < 20
                || &buf[..4] != b"DSUC"
                || u16::from_le_bytes([buf[6], buf[7]]) as usize + 16 != n
            {
                continue;
            }
            let hash: [u8; 4] = buf[8..12].try_into().unwrap();
            seal(&mut buf[..n]);
            if buf[8..12] != hash {
                continue;
            }
            let msg = u32::from_le_bytes(buf[16..20].try_into().unwrap());
            let bt = pads[0];
            let mut reply = match msg {
                0x100000 => {
                    let mut b = header(msg, 24, bt);
                    b[20..22].copy_from_slice(&1001u16.to_le_bytes());
                    b
                }
                0x100001 if n >= 25 => {
                    let count = u32::from_le_bytes(buf[20..24].try_into().unwrap()) as usize;
                    if count <= 4 && n == 24 + count {
                        for i in buf[24..n]
                            .iter()
                            .copied()
                            .map(usize::from)
                            .filter(|i| *i < 4)
                        {
                            let mut reply = header(msg, 32, pads.get(i).copied().unwrap_or(false));
                            reply[20] = i as u8;
                            reply[29] = i as u8 + 1;
                            if i >= pads.len() || !online[i] {
                                reply[21..32].fill(0);
                            }
                            seal(&mut reply);
                            let _ = self.sock.send_to(&reply, addr);
                        }
                    }
                    continue;
                }
                0x100002 if n >= 28 => {
                    for i in 0..pads.len() {
                        let mut identity = MAC;
                        identity[5] += i as u8;
                        if buf[20] == 0
                            || buf[20] & 1 != 0 && buf[21] == i as u8
                            || buf[20] & 2 != 0 && buf[22..28] == identity
                        {
                            self.clients.retain(|(a, k, _)| *a != addr || *k != i);
                            if self.clients.len() < 32 {
                                self.clients.push((addr, i, Instant::now()))
                            }
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            seal(&mut reply);
            let _ = self.sock.send_to(&reply, addr);
        }
    }
}
pub struct Stream {
    stop: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Stream {
    #[cfg(test)]
    pub fn start(d: &Device) -> io::Result<Self> {
        Self::open(d, 26760, false, false)
    }
    #[cfg(test)]
    pub fn open(d: &Device, port: u16, all: bool, windows: bool) -> io::Result<Self> {
        let mut inputs = vec![Device::select(Some(&d.identity))?];
        while all && inputs.len() < 4 {
            let Ok(d) = Device::matching(|id| !inputs.iter().any(|x| x.identity == id)) else {
                break;
            };
            inputs.push(d)
        }
        Self::ordered(
            d,
            port,
            all,
            windows,
            std::array::from_fn(|i| inputs.get(i + 1).map(|d| d.identity.clone())),
        )
    }
    pub fn ordered(
        d: &Device,
        port: u16,
        all: bool,
        windows: bool,
        order: [Option<String>; 3],
    ) -> io::Result<Self> {
        let mut ids = vec![Some(d.identity.clone())];
        if all {
            ids.extend(order);
        }
        let mut inputs = vec![Some(Device::select(Some(&d.identity))?)];
        for id in &ids[1..] {
            inputs.push(id.as_deref().and_then(|id| Device::select(Some(id)).ok()));
        }
        let mut server = Server::new(port)?;
        let (stop, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let start = Instant::now();
            let mut retry = start;
            let mut counts = [0u32; 4];
            let mut pads = vec![false; ids.len()];
            let mut online = [false; 4];
            while let Err(mpsc::TryRecvError::Empty) = rx.try_recv() {
                let now = Instant::now();
                for (i, src) in inputs.iter_mut().enumerate() {
                    if src.is_none() && now >= retry {
                        *src = ids[i]
                            .as_deref()
                            .and_then(|id| Device::select(Some(id)).ok());
                    }
                    online[i] = src.is_some();
                    pads[i] = src.as_ref().is_some_and(|d| d.bt);
                }
                if now >= retry {
                    retry = now + Duration::from_secs(1);
                }
                server.receive(&pads, &online);
                let mut busy = false;
                for (i, src) in inputs.iter_mut().enumerate() {
                    if !online[i] {
                        continue;
                    }
                    let Some(device) = src.as_mut() else { continue };
                    match device.next() {
                        Ok(Some(f)) => {
                            busy = true;
                            counts[i] = counts[i].wrapping_add(1);
                            if server.clients.iter().any(|(_, k, _)| *k == i) {
                                let mut packet = data(
                                    f,
                                    device.bt,
                                    counts[i],
                                    start.elapsed().as_micros() as u64,
                                    windows,
                                );
                                packet[20] = i as u8;
                                packet[29] = 1 + i as u8;
                                seal(&mut packet);
                                for (a, k, _) in &server.clients {
                                    if *k == i {
                                        let _ = server.sock.send_to(&packet, a);
                                    }
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(_) => {
                            online[i] = false;
                            *src = None;
                        }
                    }
                }
                if !busy {
                    #[cfg(windows)]
                    thread::sleep(Duration::from_millis(1));
                    #[cfg(not(windows))]
                    {
                        use std::os::fd::AsRawFd;
                        let mut fds = [libc::pollfd {
                            fd: -1,
                            events: libc::POLLIN,
                            revents: 0,
                        }; 5];
                        fds[0].fd = server.sock.as_raw_fd();
                        for (i, src) in inputs.iter().enumerate() {
                            if let Some(device) = src {
                                fds[i + 1].fd = device.input_fd();
                            }
                        }
                        // The socket and HID handles stay alive through this bounded wait.
                        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, 8) };
                        if n < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted
                        {
                            return;
                        }
                    }
                }
            }
        });
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
    pub fn stopped(&self) -> bool {
        self.worker.as_ref().is_none_or(|h| h.is_finished())
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
#[test]
fn localhost() {
    let mut server = Server::new(0).unwrap();
    let client = UdpSocket::bind("127.0.0.1:0").unwrap();
    client
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    for (msg, size) in [(0x100000, 20), (0x100001, 25), (0x100002, 28)] {
        let mut q = header(msg, size, false);
        q[..4].copy_from_slice(b"DSUC");
        if msg == 0x100001 {
            q[20] = 1
        }
        seal(&mut q);
        client
            .send_to(&q, server.sock.local_addr().unwrap())
            .unwrap();
        server.receive(&[false], &[true; 4]);
        if msg != 0x100002 {
            let mut b = [0; 100];
            let n = client.recv(&mut b).unwrap();
            assert_eq!(&b[..4], b"DSUS");
            let orig = b;
            seal(&mut b[..n]);
            assert_eq!(b, orig)
        }
    }
    assert_eq!(server.clients.len(), 1);
    let b = data(
        Frame {
            buttons: 2,
            motion: [16, 0, 0, 8192, 0, 0],
            ..Default::default()
        },
        false,
        7,
        540,
        false,
    );
    assert_eq!(b[37], 64);
    assert_eq!(b[49], 255);
    assert_eq!(&b[76..80], &1f32.to_le_bytes());
    assert_eq!(&b[88..92], &1f32.to_le_bytes());
}
#[test]
#[ignore]
fn live_stream_and_native() -> io::Result<()> {
    let d = Device::open()?;
    let mut bridge = crate::bridge::Bridge::start(
        &d,
        crate::bridge::Profile {
            output_mode: 3,
            ..Default::default()
        },
    )?;
    for windows in [false, true] {
        let stream = if windows {
            Stream::open(&d, 26760, false, true)?
        } else {
            Stream::start(&d)?
        };
        let client = UdpSocket::bind("127.0.0.1:0")?;
        client.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut q = header(0x100002, 28, false);
        q[..4].copy_from_slice(b"DSUC");
        seal(&mut q);
        client.send_to(&q, "127.0.0.1:26760")?;
        for _ in 0..50 {
            let mut b = [0; 101];
            assert_eq!(client.recv(&mut b)?, 100);
            assert_eq!(&b[..4], b"DSUS");
            let orig = b;
            seal(&mut b[..100]);
            assert_eq!(b, orig);
        }
        assert!(!bridge.finished());
        drop(stream);
    }
    bridge.end()
}
#[test]
fn second_slot() -> io::Result<()> {
    let mut s = Server::new(0)?;
    let c = UdpSocket::bind("127.0.0.1:0")?;
    let mut b = header(0x100002, 28, false);
    b[..4].copy_from_slice(b"DSUC");
    b[20] = 1;
    b[21] = 1;
    seal(&mut b);
    c.send_to(&b, s.sock.local_addr()?)?;
    s.receive(&[false, true], &[true; 4]);
    assert_eq!(s.clients.len(), 1);
    assert_eq!(s.clients[0].1, 1);
    Ok(())
}

#[test]
fn coordinate_modes() {
    for (w, expect) in [
        (false, [1., 0.5, -0.25, 1., 2., 3.]),
        (true, [-1., -0.5, -0.25, 1., -2., -3.]),
    ] {
        let b = data(
            Frame {
                motion: [16, 32, 48, 8192, 4096, 2048],
                ..Default::default()
            },
            false,
            1,
            1000,
            w,
        );
        for (v, x) in b[76..100].as_chunks::<4>().0.iter().zip(expect) {
            assert_eq!(f32::from_le_bytes(*v), x);
        }
    }
}

#[cfg(all(test, not(windows)))]
#[test]
#[ignore]
fn mixed_motion_stream() -> io::Result<()> {
    let d = Device::open()?;
    if Device::matching(|id| id != d.identity).is_err() {
        println!("Requires two controllers");
        return Ok(());
    }
    let _stream = Stream::open(&d, 26761, true, false)?;
    let client = UdpSocket::bind("127.0.0.1:0")?;
    client.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut q = header(0x100002, 28, false);
    q[..4].copy_from_slice(b"DSUC");
    seal(&mut q);
    client.send_to(&q, "127.0.0.1:26761")?;
    let mut count = [0; 2];
    let mut last = [0; 2];
    for _ in 0..500 {
        let mut b = [0; 101];
        assert_eq!(client.recv(&mut b)?, 100);
        let orig = b;
        seal(&mut b[..100]);
        assert_eq!(orig, b);
        let i = b[20] as usize;
        if i >= 2 {
            continue;
        }
        assert_eq!(b[29], 1 + i as u8);
        let n = u32::from_le_bytes(b[32..36].try_into().unwrap());
        assert!(n > last[i]);
        last[i] = n;
        count[i] += 1;
    }
    println!("motion packets {count:?}");
    assert!(count.iter().all(|n| *n > 0));
    Ok(())
}
