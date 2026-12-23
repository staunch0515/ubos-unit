//! TLS on the Server's endpoint (PH-3 step 6, DEC-124; NR-SEC-004, FR-OPS-014,
//! DSN-NOD-608).
//!
//! The Server terminates TLS itself, with `rustls` on the `ring` provider: a single-node
//! deployment then needs no reverse proxy, and no hop of external traffic is plain HTTP.
//! The protocol versions offered are **TLS 1.3 only** — a client that offers TLS 1.2 or
//! older gets a `protocol_version` alert — with the three TLS 1.3 cipher suites of the
//! provider (AES-256-GCM, AES-128-GCM, ChaCha20-Poly1305). The application protocol is
//! HTTP/1.1 (`http/1.1` in ALPN), which carries the REST facade, UBTP over HTTP and
//! WebSocket, server-sent events and the web client.
//!
//! The certificate chain and the private key are PEM files named by `tls.certificate` and
//! `tls.key`. [`Live`] keeps the configuration in use and reads the files again on
//! request (SIGHUP), so that a renewed certificate is served without a restart; when the
//! new files do not load, the configuration in use stays.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio_rustls::rustls;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};
use ubos_dvm::types::BpaError;

fn fail(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m.into())
}

/// The server configuration of a certificate chain and its key: TLS 1.3 only, HTTP/1.1.
/// Refuses a file that is not PEM, an empty chain, a key that does not belong to the
/// certificate and a key type the provider cannot sign TLS 1.3 handshakes with.
pub fn load(certificate: &Path, key: &Path) -> Result<Arc<rustls::ServerConfig>, BpaError> {
    let read = |p: &Path| std::fs::read(p).map_err(|e| fail(format!("{}: {e}", p.display())));
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&read(certificate)?)
        .collect::<Result<_, _>>()
        .map_err(|e| {
            fail(format!(
                "{}: not a PEM certificate: {e}",
                certificate.display()
            ))
        })?;
    if chain.is_empty() {
        return Err(fail(format!(
            "{}: no certificate in the file",
            certificate.display()
        )));
    }
    let key_der = PrivateKeyDer::from_pem_slice(&read(key)?)
        .map_err(|e| fail(format!("{}: not a PEM private key: {e}", key.display())))?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| fail(format!("TLS 1.3: {e}")))?
        .with_no_client_auth()
        .with_single_cert(chain, key_der)
        .map_err(|e| {
            fail(format!(
                "{} and {}: {e}",
                certificate.display(),
                key.display()
            ))
        })?;
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(cfg))
}

/// The TLS configuration in use, replaceable while the Server runs.
pub struct Live {
    certificate: PathBuf,
    key: PathBuf,
    current: RwLock<Arc<rustls::ServerConfig>>,
}

impl Live {
    /// Load the files; an error stops the start.
    pub fn open(certificate: &Path, key: &Path) -> Result<Arc<Live>, BpaError> {
        Ok(Arc::new(Live {
            certificate: certificate.to_path_buf(),
            key: key.to_path_buf(),
            current: RwLock::new(load(certificate, key)?),
        }))
    }

    /// The configuration new connections are accepted with.
    pub fn current(&self) -> Arc<rustls::ServerConfig> {
        self.current.read().expect("tls").clone()
    }

    /// Read the files again (a renewed certificate); on an error the configuration in use
    /// stays and the error is returned.
    pub fn reload(&self) -> Result<(), BpaError> {
        let next = load(&self.certificate, &self.key)?;
        *self.current.write().expect("tls") = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/tls")
            .join(name)
    }

    /// A client that trusts the test certificate and offers the given protocol versions.
    fn client(versions: &[&'static rustls::SupportedProtocolVersion]) -> rustls::ClientConnection {
        let mut roots = rustls::RootCertStore::empty();
        for c in CertificateDer::pem_file_iter(fixture("test.crt")).expect("certificate") {
            roots.add(c.expect("pem")).expect("root");
        }
        let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_protocol_versions(versions)
        .expect("versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
        rustls::ClientConnection::new(Arc::new(cfg), "localhost".try_into().expect("name"))
            .expect("client")
    }

    /// Run a handshake between a client and a server in memory; the error of either side.
    fn handshake(
        mut c: rustls::ClientConnection,
        mut s: rustls::ServerConnection,
    ) -> Result<(rustls::ClientConnection, rustls::ServerConnection), rustls::Error> {
        let mut buf = Vec::new();
        for _ in 0..20 {
            if !c.is_handshaking() && !s.is_handshaking() {
                break;
            }
            buf.clear();
            while c.wants_write() {
                c.write_tls(&mut buf).expect("write");
            }
            let mut r = &buf[..];
            while !r.is_empty() {
                s.read_tls(&mut r).expect("read");
                // the alert the server answers with reaches the client below
                if let Err(e) = s.process_new_packets() {
                    let mut out = Vec::new();
                    while s.wants_write() {
                        s.write_tls(&mut out).expect("write");
                    }
                    let mut o = &out[..];
                    while !o.is_empty() {
                        c.read_tls(&mut o).expect("read");
                        let _ = c.process_new_packets();
                    }
                    return Err(e);
                }
            }
            buf.clear();
            while s.wants_write() {
                s.write_tls(&mut buf).expect("write");
            }
            let mut r = &buf[..];
            while !r.is_empty() {
                c.read_tls(&mut r).expect("read");
                c.process_new_packets()?;
            }
        }
        Ok((c, s))
    }

    fn server() -> rustls::ServerConnection {
        let cfg = load(&fixture("test.crt"), &fixture("test.key")).expect("configuration");
        rustls::ServerConnection::new(cfg).expect("server")
    }

    #[test]
    fn a_tls13_client_connects_and_gets_http11() {
        let (mut c, mut s) =
            handshake(client(&[&rustls::version::TLS13]), server()).expect("handshake");
        assert_eq!(c.protocol_version(), Some(rustls::ProtocolVersion::TLSv1_3));
        // application data passes
        c.writer().write_all(b"ping").expect("write");
        let mut wire = Vec::new();
        c.write_tls(&mut wire).expect("tls");
        s.read_tls(&mut &wire[..]).expect("read");
        s.process_new_packets().expect("packets");
        let mut got = [0u8; 4];
        s.reader().read_exact(&mut got).expect("read");
        assert_eq!(&got, b"ping");
        let cfg = load(&fixture("test.crt"), &fixture("test.key")).expect("configuration");
        assert_eq!(cfg.alpn_protocols, vec![b"http/1.1".to_vec()]);
    }

    #[test]
    fn a_client_that_offers_tls12_only_is_refused() {
        let e = handshake(client(&[&rustls::version::TLS12]), server()).expect_err("no TLS 1.2");
        assert!(
            matches!(
                e,
                rustls::Error::PeerIncompatible(_) | rustls::Error::AlertReceived(_)
            ),
            "{e:?}"
        );
        // a client that offers both ends on TLS 1.3
        let (c, _) = handshake(
            client(&[&rustls::version::TLS12, &rustls::version::TLS13]),
            server(),
        )
        .expect("handshake");
        assert_eq!(c.protocol_version(), Some(rustls::ProtocolVersion::TLSv1_3));
    }

    #[test]
    fn files_that_are_not_a_certificate_and_its_key_are_refused() {
        let crt = fixture("test.crt");
        let key = fixture("test.key");
        // a key in the place of the certificate, a certificate in the place of the key
        assert!(load(&key, &key).is_err());
        assert!(load(&crt, &crt).is_err());
        // a key that does not belong to the certificate
        let e = load(&crt, &fixture("other.key")).expect_err("another key");
        assert_eq!(e.code, "MODEL.INVALID_VALUE");
        // a missing file names its path
        let e = load(&fixture("none.crt"), &key).expect_err("missing");
        assert!(e.message.contains("none.crt"), "{}", e.message);
    }

    #[test]
    fn a_reload_that_fails_keeps_the_configuration_in_use() {
        let d = std::env::temp_dir().join(format!("ubos-tls-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        let (crt, key) = (d.join("tls.crt"), d.join("tls.key"));
        std::fs::copy(fixture("test.crt"), &crt).expect("copy");
        std::fs::copy(fixture("test.key"), &key).expect("copy");
        let live = Live::open(&crt, &key).expect("open");
        let first = live.current();
        live.reload().expect("the same files load again");
        assert!(!Arc::ptr_eq(&first, &live.current()));
        let second = live.current();
        std::fs::write(&key, "not a key").expect("write");
        assert!(live.reload().is_err());
        assert!(Arc::ptr_eq(&second, &live.current()));
        let _ = std::fs::remove_dir_all(d);
    }
}
