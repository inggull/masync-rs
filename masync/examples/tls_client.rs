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
    let root = rustls::pki_types::CertificateDer::from_pem_file("certs/root.pem")?;
    let chain = rustls::pki_types::CertificateDer::from_pem_file("certs/chain.pem")?;
    let mut cert_store = rustls::RootCertStore::empty();
    let (add, ign) = cert_store.add_parsable_certificates(vec![root, chain]);
    println!("Added {} certificates and ignored {} certificates", add, ign);
    let config = std::sync::Arc::new(rustls::ClientConfig::builder().with_root_certificates(cert_store).with_no_client_auth());
    // allow using SSLKEYLOGFILE environment variable
    // config.key_log = std::sync::Arc::new(rustls::KeyLogFile::new());
    // `rustls`에서는 인증 과정에서 최종 엔티티 인증서에 추가 확장자인 Subject Alternative Name(SAN) 항목을 요구해야 한다
    let server_name = rustls::pki_types::ServerName::DnsName("example.com".try_into()?);
    match masync::net::TcpStream::connect(addr.trim_end().parse()?).await {
        Ok(mut tcp_stream) => {
            let mut conn = rustls::ClientConnection::new(config.clone(), server_name)?;
            // TCP 스트림과 TLS 연결을 통합한다
            let mut tls_stream = masync::net::TlsClientStream::new(&mut conn, &mut tcp_stream);
            // 핸드셰이크 과정이 완료될 때까지 기다린다
            tls_stream.complete_io().await?;
            println!("\x1b[92mConnected to the server\x1b[0m from \x1b[94m{}\x1b[0m", tls_stream.addr());
            println!("Current ciphersuite: \x1b[94m{}\x1b[0m", tls_stream.conn().negotiated_cipher_suite().unwrap().suite().as_str().unwrap());
            let mut buf = [0; 1024];
            let mut message = String::new();
            let mut message_trimmed: &str;
            let mut read_len;
            println!("\x1b[94mEnter Ctrl+Q to disconnect from the server\x1b[0m");
            loop {
                // 암호화 메시지를 수신한다
                read_len = tls_stream.read(&mut buf).await?;
                if 0 < read_len {
                    println!("Received {} bytes message from the server: \x1b[93m{}\x1b[0m", read_len, String::from_utf8_lossy(&buf[0..read_len]));
                } else {
                    println!("Received close notify from the server");
                    break;
                }
                loop {
                    print!("> ");
                    std::io::stdout().flush()?;
                    read_len = std::io::stdin().read_line(&mut message)?;
                    message_trimmed = message[..read_len].trim_end();
                    if !message_trimmed.is_empty() {
                        break;
                    }
                    message.clear();
                }
                if message_trimmed.as_bytes() == [17] {
                    // TLS 통신의 종료 알림을 버퍼에 추가한다
                    tls_stream.conn().send_close_notify();
                    // 출력 버퍼를 비워서 메시지 발신을 완료한다
                    tls_stream.flush().await?;
                    println!("Sent close notify to the server");
                } else {
                    // 입력 받은 메시지를 서버로 발신한다
                    tls_stream.write_all(message_trimmed.as_bytes()).await?;
                    // 출력 버퍼를 비워서 메시지 발신을 완료한다
                    tls_stream.flush().await?;
                    message.clear();
                }
            }
            // 암호화 통신이 종료되면 비암호화 통신으로 전환한다
            loop {
                // 비암호화 메시지를 수신한다
                read_len = tcp_stream.read(&mut buf).await?;
                if 0 < read_len {
                    println!("Received {} bytes message from the server: \x1b[93m{}\x1b[0m", read_len, String::from_utf8_lossy(&buf[0..read_len]));
                } else {
                    println!("Received shutdown from the server");
                    break;
                }
            }
            println!("\x1b[91mDisconnected to the server\x1b[0m from \x1b[94m{}\x1b[0m", tcp_stream.addr());
        }
        Err(e) => eprintln!("{}", e),
    }
    Ok(())
}
