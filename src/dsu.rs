// Local DSU/Cemuhook protocol, port zero. No hardware address is exposed.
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
fn data(f: Frame, bt: bool, n: u32, us: u64) -> Vec<u8> {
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
            b[76 + i * 4..80 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    seal(&mut b);
    b
}
struct Server {
    sock: UdpSocket,
    clients: Vec<(SocketAddr, Instant)>,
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
    fn receive(&mut self, bt: bool) {
        self.clients
            .retain(|(_, time)| time.elapsed() < Duration::from_secs(5));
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
            let hash = buf[8..12].to_vec();
            seal(&mut buf[..n]);
            if buf[8..12] != hash {
                continue;
            }
            let msg = u32::from_le_bytes(buf[16..20].try_into().unwrap());
            let mut reply = match msg {
                0x100000 => {
                    let mut b = header(msg, 24, bt);
                    b[20..22].copy_from_slice(&1001u16.to_le_bytes());
                    b
                }
                0x100001 if n >= 25 && buf[24..n].contains(&0) => header(msg, 32, bt),
                0x100002
                    if n >= 28
                        && (buf[20] == 0
                            || (buf[20] & 1 != 0 && buf[21] == 0)
                            || (buf[20] & 2 != 0 && buf[22..28] == MAC)) =>
                {
                    self.clients.retain(|(a, _)| *a != addr);
                    if self.clients.len() < 8 {
                        self.clients.push((addr, Instant::now()))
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
    pub fn start(d: &Device) -> io::Result<Self> {
        let mut src = Device::select(Some(&d.identity))?;
        let mut server = Server::new(26760)?;
        let (stop, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let start = Instant::now();
            let mut n = 0u32;
            while let Err(mpsc::TryRecvError::Empty) = rx.try_recv() {
                server.receive(src.bt);
                match src.next() {
                    Ok(Some(f)) => {
                        n = n.wrapping_add(1);
                        if !server.clients.is_empty() {
                            let packet = data(f, src.bt, n, start.elapsed().as_micros() as u64);
                            for (a, _) in &server.clients {
                                let _ = server.sock.send_to(&packet, a);
                            }
                        }
                    }
                    Ok(None) => thread::sleep(Duration::from_millis(2)),
                    Err(_) => break,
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
        server.receive(false);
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
    let stream = Stream::start(&d)?;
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
    bridge.end()
}
