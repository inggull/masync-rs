// Copyright 2025 Junseop Weon

// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at

//     http://www.apache.org/licenses/LICENSE-2.0

// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::io::{Read, Write};

enum Status {
    Awaited(std::task::Waker),
    Happened,
}

// 비동기 네트워크 입출력을 가능하게 하는 `Poller`를 구현한다
struct Poller {
    registry: mio::Registry,
    statuses: std::sync::Mutex<std::collections::HashMap<mio::Token, Status>>,
}

impl Poller {
    pub fn get() -> &'static Self {
        static POLLER: std::sync::OnceLock<Poller> = std::sync::OnceLock::new();
        POLLER.get_or_init(|| -> Self {
            let poll = mio::Poll::new().expect("Failed to initialize mio");
            let poller = Self {
                registry: poll.registry().try_clone().expect("Failed to clone registry"),
                statuses: std::sync::Mutex::new(std::collections::HashMap::new()),
            };
            std::thread::spawn(|| run(poll));
            poller
        })
    }

    fn create_token(&self) -> mio::Token {
        static CURRENT_TOKEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        mio::Token(CURRENT_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }

    pub fn poll(&self, token: mio::Token, ctx: &mut std::task::Context) -> std::task::Poll<std::io::Result<()>> {
        let mut statuses = self.statuses.lock().unwrap();
        match statuses.entry(token) {
            // 토큰이 비어 있으므로 상태를 추가한다
            std::collections::hash_map::Entry::Vacant(vacant) => {
                vacant.insert(Status::Awaited(ctx.waker().clone()));
                std::task::Poll::Pending
            }
            std::collections::hash_map::Entry::Occupied(mut occupied) => {
                match occupied.get() {
                    Status::Awaited(waker) => {
                        if !waker.will_wake(ctx.waker()) {
                            occupied.insert(Status::Awaited(ctx.waker().clone()));
                        }
                        std::task::Poll::Pending
                    }
                    Status::Happened => {
                        occupied.remove();
                        std::task::Poll::Ready(Ok(()))
                    }
                }
            }
        }
    }
}

fn run(mut poll: mio::Poll) -> Result<(), std::io::Error> {
    let poller = Poller::get();
    let mut events = mio::Events::with_capacity(1024);
    loop {
        // 타임 아웃이 없으므로 이벤트가 발생할 때까지 무한정 차단된다
        poll.poll(&mut events, None)?;
        for event in &events {
            let mut statuses = poller.statuses.lock().unwrap();
            // 발생한 이벤트에 해당하는 토큰이 있다면 `Happened` 상태로 변경하고 깨워야 할 `Waker`가 있다면 깨운다
            if let Some(Status::Awaited(waker)) = statuses.insert(event.token(), Status::Happened) {
                waker.wake();
            }
        }
    }
}

// 비동기 UDP 소켓을 구현한다
pub struct UdpSocket {
    udp_socket: mio::net::UdpSocket,
    token: mio::Token,
}

impl UdpSocket {
    pub fn bind(addr: std::net::SocketAddr) -> Result<Self, std::io::Error> {
        let mut udp_socket = mio::net::UdpSocket::bind(addr)?;
        let poller = Poller::get();
        let token = poller.create_token();
        poller.registry.register(&mut udp_socket, token, mio::Interest::READABLE | mio::Interest::WRITABLE)?;
        Ok(Self { udp_socket, token })
    }

    pub async fn send_to(&self, buf: &[u8], target: std::net::SocketAddr) -> Result<usize, std::io::Error> {
        loop {
            match self.udp_socket.send_to(buf, target) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn recv_form(&self, buf: &mut [u8]) -> Result<(usize, std::net::SocketAddr), std::io::Error> {
        loop {
            match self.udp_socket.recv_from(buf) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for UdpSocket {
    fn drop(&mut self) {
        let _ = Poller::get().registry.deregister(&mut self.udp_socket);
    }
}

// 비동기 TCP 소켓을 구현한다
pub struct TcpListener {
    tcp_listener: mio::net::TcpListener,
    token: mio::Token,
}

impl TcpListener {
    pub async fn bind(addr: std::net::SocketAddr) -> Result<Self, std::io::Error> {
        let mut tcp_listener = mio::net::TcpListener::bind(addr)?;
        let poller = Poller::get();
        let token = poller.create_token();
        poller.registry.register(&mut tcp_listener, token, mio::Interest::READABLE)?;
        Ok(Self { tcp_listener, token })
    }

    pub async fn accept(&self) -> Result<TcpStream, std::io::Error> {
        loop {
            match self.tcp_listener.accept() {
                Ok((mut tcp_stream, addr)) => {
                    let poller = Poller::get();
                    let token = poller.create_token();
                    poller.registry.register(&mut tcp_stream, token, mio::Interest::READABLE | mio::Interest::WRITABLE)?;
                    return Ok(TcpStream { tcp_stream, addr, token });
                },
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for TcpListener {
    fn drop(&mut self) {
        let _ = Poller::get().registry.deregister(&mut self.tcp_listener);
    }
}

pub struct TcpStream {
    tcp_stream: mio::net::TcpStream,
    addr: std::net::SocketAddr,
    token: mio::Token,
}

impl TcpStream {
    pub async fn connect(addr: std::net::SocketAddr) -> Result<Self, std::io::Error> {
        let mut tcp_stream = mio::net::TcpStream::connect(addr.clone())?;
        let poller = Poller::get();
        let token = poller.create_token();
        poller.registry.register(&mut tcp_stream, token, mio::Interest::READABLE)?;
        Ok(Self { tcp_stream, addr, token })
    }

    pub async fn write(&mut self, buffer: &[u8]) -> Result<usize, std::io::Error> {
        loop {
            match self.tcp_stream.write(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn write_all(&mut self, buffer: &[u8]) -> Result<(), std::io::Error> {
        loop {
            match self.tcp_stream.write_all(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, std::io::Error> {
        loop {
            match self.tcp_stream.read(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn flush(&mut self) -> Result<(), std::io::Error> {
        loop {
            match self.tcp_stream.flush() {
                Ok(_) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn shutdown(&mut self, how: std::net::Shutdown) -> Result<(), std::io::Error> {
        loop {
            match self.tcp_stream.shutdown(how) {
                Ok(_) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub fn stream(&mut self) -> &mut mio::net::TcpStream {
        &mut self.tcp_stream
    }

    pub fn addr(&self) -> std::net::SocketAddr {
        self.addr
    }

    pub fn local_addr(&self) -> Result<std::net::SocketAddr, std::io::Error> {
        self.tcp_stream.local_addr()
    }
}

impl Drop for TcpStream {
    fn drop(&mut self) {
        let _ = Poller::get().registry.deregister(&mut self.tcp_stream);
    }
}

pub struct TlsServerStream<'a> {
    tls_stream: rustls::Stream<'a, rustls::ServerConnection, mio::net::TcpStream>,
    addr: std::net::SocketAddr,
    token: mio::Token,
}

impl<'a> TlsServerStream<'a> {
    pub fn new(conn: &'a mut rustls::ServerConnection, tcp_stream: &'a mut TcpStream) -> Self {
        let tls_stream = rustls::Stream::new(conn, &mut tcp_stream.tcp_stream);
        Self { tls_stream, addr: tcp_stream.addr, token: tcp_stream.token}
    }

    pub async fn complete_io(&mut self) -> Result<(usize, usize), std::io::Error> {
        loop {
            match self.tls_stream.conn.complete_io(&mut self.tls_stream.sock) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn write(&mut self, buffer: &[u8]) -> Result<usize, std::io::Error> {
        loop {
            match self.tls_stream.write(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn write_all(&mut self, buffer: &[u8]) -> Result<(), std::io::Error> {
        loop {
            match self.tls_stream.write_all(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, std::io::Error> {
        loop {
            match self.tls_stream.read(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn flush(&mut self) -> Result<(), std::io::Error> {
        loop {
            match self.tls_stream.flush() {
                Ok(_) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub fn conn(&mut self) -> &mut rustls::ServerConnection {
        self.tls_stream.conn
    }

    pub fn addr(&self) -> std::net::SocketAddr {
        self.addr
    }
}

pub struct TlsClientStream<'a> {
    tls_stream: rustls::Stream<'a, rustls::ClientConnection, mio::net::TcpStream>,
    addr: std::net::SocketAddr,
    token: mio::Token,
}

impl<'a> TlsClientStream<'a> {
    pub fn new(conn: &'a mut rustls::ClientConnection, tcp_stream: &'a mut TcpStream) -> Self {
        let tls_stream = rustls::Stream::new(conn, &mut tcp_stream.tcp_stream);
        Self { tls_stream, addr: tcp_stream.addr, token: tcp_stream.token}
    }

    pub async fn complete_io(&mut self) -> Result<(usize, usize), std::io::Error> {
        loop {
            match self.tls_stream.conn.complete_io(&mut self.tls_stream.sock) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn write(&mut self, buffer: &[u8]) -> Result<usize, std::io::Error> {
        loop {
            match self.tls_stream.write(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn write_all(&mut self, buffer: &[u8]) -> Result<(), std::io::Error> {
        loop {
            match self.tls_stream.write_all(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, std::io::Error> {
        loop {
            match self.tls_stream.read(buffer) {
                Ok(val) => return Ok(val),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn flush(&mut self) -> Result<(), std::io::Error> {
        loop {
            match self.tls_stream.flush() {
                Ok(_) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::future::poll_fn(|ctx| Poller::get().poll(self.token, ctx)).await?
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub fn conn(&mut self) -> &mut rustls::ClientConnection {
        self.tls_stream.conn
    }

    pub fn addr(&self) -> std::net::SocketAddr {
        self.addr
    }
}