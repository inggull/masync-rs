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
use rustls::pki_types::pem::PemObject;

#[masync::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    print!("{{ip}}:{{port}} > ");
    std::io::stdout().flush()?;
    let mut addr = String::new();
    std::io::stdin().read_line(&mut addr)?;
    // TLS 설정
    // `rustls`에서는 최종 엔티티 인증서에 Subject Alternative Name(SAN) 확장자가 반드시 있어야 인증에 성공할 수 있다
    let cert = rustls::pki_types::CertificateDer::from_pem_file("certs/cert.pem")?;
    let chain = rustls::pki_types::CertificateDer::from_pem_file("certs/chain.pem")?;
    let privkey = rustls::pki_types::PrivateKeyDer::from_pem_file("certs/privkey.pem")?;
    // 서버와 클라이언트 간 단방향 인증만 하고, 단일 인증서와 개인키로만 인증하도록 설정한다
    let config = rustls::ServerConfig::builder().with_no_client_auth().with_single_cert(vec![cert, chain], privkey)?;
    // allow using SSLKEYLOGFILE environment variable
    // config.key_log = std::sync::Arc::new(rustls::KeyLogFile::new());
    let config = std::sync::Arc::new(config);
    println!("Server is running");
    let listener = masync::net::TcpListener::bind(addr.trim_end().parse()?).await?;
    let mut buf = [0; 1024];
    let mut read_len;
    loop {
        match listener.accept().await {
            Ok(mut tcp_stream) => {
                let mut conn = rustls::ServerConnection::new(config.clone())?;
                // TCP 스트림과 TLS 연결을 통합한다
                let mut tls_stream = masync::net::TlsServerStream::new(&mut conn, &mut tcp_stream);
                // 핸드셰이크 과정이 완료될 때까지 기다린다
                tls_stream.complete_io().await?;
                println!("\x1b[92mConnected to the client\x1b[0m from \x1b[94m{}\x1b[0m", tls_stream.addr());
                println!("Current ciphersuite: \x1b[94m{}\x1b[0m", tls_stream.conn().negotiated_cipher_suite().unwrap().suite().as_str().unwrap());
                tls_stream.write_all(b"Hello, client!").await?;
                // 출력 버퍼를 비워서 메시지 발신을 완료한다
                tls_stream.flush().await?;
                loop {
                    read_len = tls_stream.read(&mut buf).await?;
                    if 0 < read_len {
                        println!("Received {} bytes message from the client: \x1b[93m{}\x1b[0m", read_len, String::from_utf8_lossy(&buf[0..read_len]));
                        // 수신 메시지의 내용으로 회신한다
                        tls_stream.write_all(&buf[..read_len]).await?;
                        // 출력 버퍼를 비워서 메시지 발신을 완료한다
                        tls_stream.flush().await?;
                    } else {
                        println!("Received close notify from the client");
                        // TLS 통신의 종료 알림을 버퍼에 추가한다
                        tls_stream.conn().send_close_notify();
                        // 출력 버퍼를 비워서 메시지 발신을 완료한다
                        tls_stream.flush().await?;
                        println!("Sent close notify to the client");
                        break;
                    }
                }
                // 상대방에게 TCP 통신의 종료를 알린다
                tcp_stream.shutdown(std::net::Shutdown::Both).await?;
                println!("\x1b[91mDisconnected to the client\x1b[0m from \x1b[94m{}\x1b[0m", tcp_stream.addr());
            }
            Err(e) => eprintln!("{}", e),
        }
    }
}