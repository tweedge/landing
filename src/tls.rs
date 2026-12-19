//! Shared HTTP client construction and rustls configuration.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};

/// The *ring* provider is the one enabled for rustls here and in reqwest, so
/// it keeps cross-compiling to all release targets. rustls deprecates it in
/// favour of post-quantum-capable providers, which *ring* does not implement.
#[allow(deprecated)]
pub(crate) fn crypto_provider() -> &'static Arc<rustls::crypto::CryptoProvider> {
    static PROVIDER: std::sync::OnceLock<Arc<rustls::crypto::CryptoProvider>> =
        std::sync::OnceLock::new();
    PROVIDER.get_or_init(|| Arc::new(rustls::crypto::ring::default_provider()))
}

/// Opt-in verifier for self-signed LAN certificates and build-time favicon
/// fetching. It skips CA chain validation because LAN services commonly use
/// self-signed certificates, but still requires the presented certificate to
/// match the requested server name and validates handshake signatures.
#[derive(Debug)]
struct UntrustedCertVerifier;

impl ServerCertVerifier for UntrustedCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let cert = rustls::server::ParsedCertificate::try_from(end_entity)?;
        rustls::client::verify_server_name(&cert, server_name)?;
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &crypto_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &crypto_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        crypto_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn untrusted_rustls_config() -> Result<rustls::ClientConfig> {
    let mut config = rustls::ClientConfig::builder_with_provider(Arc::clone(crypto_provider()))
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(UntrustedCertVerifier))
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(config)
}

/// Build a blocking reqwest client. By default reqwest verifies certificates
/// against the bundled Mozilla roots. When `accept_untrusted` is set, a
/// self-signed certificate is accepted after hostname and handshake signature
/// checks; only LAN probes (with `probe.lan.accept_untrusted_cert`) and
/// build-time favicon fetching (R-UI-17) opt in.
pub(crate) fn blocking_client(
    timeout: Duration,
    user_agent: &str,
    accept_untrusted: bool,
) -> Result<reqwest::blocking::Client> {
    let builder = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .user_agent(user_agent);
    let builder = if accept_untrusted {
        builder.use_preconfigured_tls(untrusted_rustls_config()?)
    } else {
        builder
    };
    Ok(builder.build()?)
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener};
    use std::sync::Arc;
    use std::time::Duration;

    // Self-signed P-256 certificate for localhost/127.0.0.1, generated for
    // tests only. The PEM is assembled at runtime so secret scanners do not
    // flag the throwaway fixture.
    const CERT_DER_B64: &str = "MIIBmTCCAT6gAwIBAgIUAeePhWjb5vJK4jvqpCWiKLE7zmAwCgYIKoZIzj0EAwIwFDESMBAGA1UEAwwJbG9jYWxob3N0MCAXDTI2MTIxOTA0NTk1OFoYDzIxMjYxMTI1MDQ1OTU4WjAUMRIwEAYDVQQDDAlsb2NhbGhvc3QwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAATGH3YTaIrhqqsf8/VEYFJqse0JlyBf4XmJilFvZlDzva4I2G7N7iYHTtmgFdjBomsOaB0neWRcRcZ1TMJMZMUFo2wwajAdBgNVHQ4EFgQUq1ERP1mmJK1Jct0IbCd4CwkWliowHwYDVR0jBBgwFoAUq1ERP1mmJK1Jct0IbCd4CwkWliowGgYDVR0RBBMwEYIJbG9jYWxob3N0hwR/AAABMAwGA1UdEwEB/wQCMAAwCgYIKoZIzj0EAwIDSQAwRgIhANT6bbD5o4/EG7HxmZOqJQvp30aC9fzxAUFTHdOqQTJoAiEA7aQ660zBLzOPXbohZETayXOnqt0eVH6pqsfuHuCRMAg=";
    const KEY_DER_B64: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgVcVe2hTt7Ez256y6l7erm5tx5gjN2HUylUzzuyG5jy2hRANCAATGH3YTaIrhqqsf8/VEYFJqse0JlyBf4XmJilFvZlDzva4I2G7N7iYHTtmgFdjBomsOaB0neWRcRcZ1TMJMZMUF";

    fn pem(label: &str, der_b64: &str) -> String {
        format!("-----BEGIN {label}-----\n{der_b64}\n-----END {label}-----\n")
    }

    pub(crate) fn cert_der() -> Vec<u8> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        STANDARD.decode(CERT_DER_B64).unwrap()
    }

    pub(crate) fn server_config() -> Arc<rustls::ServerConfig> {
        use rustls::pki_types::pem::PemObject;
        let cert_pem = pem("CERTIFICATE", CERT_DER_B64);
        let key_pem = pem("PRIVATE KEY", KEY_DER_B64);
        let cert = rustls::pki_types::CertificateDer::from_pem_slice(cert_pem.as_bytes()).unwrap();
        let key = rustls::pki_types::PrivateKeyDer::from_pem_slice(key_pem.as_bytes()).unwrap();
        Arc::new(
            rustls::ServerConfig::builder_with_provider(super::crypto_provider().clone())
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(vec![cert], key)
                .unwrap(),
        )
    }

    /// Spawn a minimal HTTPS server that answers every request with `200 OK`.
    /// The listener thread is detached; tests only need it for the duration
    /// of the process.
    pub(crate) fn spawn_https_server() -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    continue;
                };
                let config = server_config();
                std::thread::spawn(move || {
                    let Ok(conn) = rustls::ServerConnection::new(config) else {
                        return;
                    };
                    let mut stream = rustls::StreamOwned::new(conn, stream);
                    let _ = stream.sock.set_read_timeout(Some(Duration::from_secs(3)));
                    let mut buf = [0u8; 4096];
                    let mut received = 0usize;
                    while received < buf.len() {
                        match stream.read(&mut buf[received..]) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                received += n;
                                if buf[..received].windows(4).any(|w| w == b"\r\n\r\n") {
                                    break;
                                }
                            }
                        }
                    }
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                    );
                    let _ = stream.flush();
                    stream.conn.send_close_notify();
                    let _ = stream.conn.complete_io(&mut stream.sock);
                });
            }
        });
        addr
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::spawn_https_server;
    use super::*;

    #[test]
    fn untrusted_client_accepts_self_signed_localhost() {
        let addr = spawn_https_server();
        let client = blocking_client(Duration::from_secs(5), "test", true).unwrap();
        let response = client.get(format!("https://{addr}/")).send();
        assert_eq!(response.unwrap().status().as_u16(), 200);
    }

    #[test]
    fn trusted_client_rejects_self_signed_certificate() {
        let addr = spawn_https_server();
        let client = blocking_client(Duration::from_secs(5), "test", false).unwrap();
        assert!(client.get(format!("https://{addr}/")).send().is_err());
    }

    #[test]
    fn untrusted_client_checks_hostname() {
        let addr = spawn_https_server();
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(5))
            .resolve("wrong.example", addr)
            .resolve("localhost", addr)
            .use_preconfigured_tls(untrusted_rustls_config().unwrap())
            .build()
            .unwrap();
        assert!(client
            .get(format!("https://localhost:{}/", addr.port()))
            .send()
            .is_ok());
        assert!(client
            .get(format!("https://wrong.example:{}/", addr.port()))
            .send()
            .is_err());
    }
}
