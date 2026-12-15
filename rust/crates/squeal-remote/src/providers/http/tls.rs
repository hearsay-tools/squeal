use super::{Stream, TlsStream};
use crate::providers::proxy::{LocalError, local, roots::add_pem, trusted_roots};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use sha2::{Digest, Sha256};
use squeal_worktree::WorktreeEnv;
use std::sync::{Arc, OnceLock};
use subtle::ConstantTimeEq;

// 032 Q4 selects ring explicitly for static musl builds.
#[allow(deprecated)]
fn default_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

#[derive(Clone, Default)]
pub enum Trust {
    #[default]
    System,
    Ca {
        pem: String,
        server_name: Option<String>,
    },
    Fingerprint {
        sha256_colon_hex: String,
    },
    Insecure,
}
fn fingerprint(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}
fn parse_pin(s: &str) -> Result<[u8; 32], LocalError> {
    let hex = s.replace(':', "");
    let mut bytes = [0; 32];
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(local("invalid certificate fingerprint"));
    }
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)
            .map_err(|_| local("invalid certificate fingerprint"))?;
    }
    Ok(bytes)
}
/// A pin substitutes only for PKI. Both modes still require a valid
/// handshake signature proving possession of the leaf's private key.
#[derive(Debug)]
struct Leaf {
    pin: Option<[u8; 32]>,
    mismatch: OnceLock<[u8; 32]>,
}
impl ServerCertVerifier for Leaf {
    fn verify_server_cert(
        &self,
        end: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        if let Some(expected) = self.pin {
            let actual: [u8; 32] = Sha256::digest(end.as_ref()).into();
            if !bool::from(expected.ct_eq(&actual)) {
                let _ = self.mismatch.set(actual);
                return Err(Error::General("certificate fingerprint mismatch".into()));
            }
        }
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(
            message,
            cert,
            sig,
            &default_provider().signature_verification_algorithms,
        )
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(
            message,
            cert,
            sig,
            &default_provider().signature_verification_algorithms,
        )
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

pub(crate) fn secure(
    socket: Stream,
    host: &str,
    trust: &Trust,
    env: &WorktreeEnv,
) -> Result<Stream, LocalError> {
    let mut name = host.trim_matches(['[', ']']);
    let builder = ClientConfig::builder_with_provider(default_provider().into())
        .with_safe_default_protocol_versions()
        .map_err(|_| local("TLS configuration failed"))?;
    let mut verifier = None;
    let builder = match trust {
        Trust::System => builder.with_root_certificates(trusted_roots(env)),
        Trust::Ca { pem, server_name } => {
            name = server_name.as_deref().unwrap_or(name);
            let mut roots = RootCertStore::empty();
            add_pem(&mut roots, pem.as_bytes());
            if roots.is_empty() {
                return Err(local("untrusted certificate (invalid CA bundle)"));
            }
            builder.with_root_certificates(roots)
        }
        Trust::Fingerprint { .. } | Trust::Insecure => {
            let pin = if let Trust::Fingerprint { sha256_colon_hex } = trust {
                Some(parse_pin(sha256_colon_hex)?)
            } else {
                None
            };
            let leaf = Arc::new(Leaf {
                pin,
                mismatch: OnceLock::new(),
            });
            verifier = Some(leaf.clone());
            builder.dangerous().with_custom_certificate_verifier(leaf)
        }
    };
    let mut config = builder.with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let server =
        ServerName::try_from(name.to_owned()).map_err(|_| local("invalid TLS server name"))?;
    let conn = ClientConnection::new(config.into(), server)
        .map_err(|_| local("TLS configuration failed"))?;
    let mut tls = TlsStream::new(conn, socket);
    while tls.conn.is_handshaking() {
        if let Err(e) = tls.conn.complete_io(&mut tls.sock) {
            if let Some(v) = verifier
                && let (Some(expected), Some(actual)) = (v.pin, v.mismatch.get())
            {
                return Err(LocalError::FingerprintMismatch {
                    expected: fingerprint(&expected),
                    actual: fingerprint(actual),
                });
            }
            return Err(e.into());
        }
    }
    Ok(Stream::Tls(Box::new(tls)))
}
