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

use std::io::Write;

#[masync::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    print!("{{ip}}:{{port}} > ");
    std::io::stdout().flush()?;
    let mut addr = String::new();
    std::io::stdin().read_line(&mut addr)?;
    let addr = addr.trim_end().parse()?;
    // UDP Socket
    let udp_sock = masync::net::UdpSocket::bind(addr)?;
    println!("Wrote {} bytes to {}", udp_sock.send_to(b"Hello, world!", addr).await?, addr);
    let mut buffer = [0u8; 64];
    let (read_len, recv_addr) = udp_sock.recv_form(&mut buffer).await?;
    println!("Read \"{}\" ({} bytes) from {}", String::from_utf8_lossy(&buffer[0..read_len]), read_len, recv_addr);
    // TCP Socket
    let mut clnt_sock = masync::net::TcpStream::connect(addr).await?;
    let tcp_listener = masync::net::TcpListener::bind(addr).await?;
    let mut serv_sock = tcp_listener.accept().await?;
    println!("Connected to client from {}", serv_sock.addr());
    clnt_sock.write(b"Hello, world!").await?;
    let read_len = serv_sock.read(&mut buffer).await?;
    println!("Read \"{}\" ({} bytes) from {}", String::from_utf8_lossy(&buffer[0..read_len]), read_len, serv_sock.addr());
    Ok(())
}