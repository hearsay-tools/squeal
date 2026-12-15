use rustls::RootCertStore;
use sha2::{Digest, Sha256};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::VecDeque,
    ffi::OsStr,
    fs,
    sync::{Arc, LazyLock, Mutex},
};

pub(crate) fn add_pem(roots: &mut RootCertStore, mut pem: &[u8]) {
    roots.add_parsable_certificates(rustls_pemfile::certs(&mut pem).filter_map(Result::ok));
}
static SYSTEM: LazyLock<RootCertStore> = LazyLock::new(|| {
    let mut roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    // Native discovery on Unix otherwise consults the daemon's SSL_CERT_FILE,
    // not the registration's. Read the distribution bundle, not ambient env.
    #[cfg(not(target_os = "macos"))]
    for path in [
        "/etc/ssl/certs/ca-certificates.crt",
        "/etc/pki/tls/certs/ca-bundle.crt",
        "/etc/ssl/ca-bundle.pem",
        "/etc/ssl/cert.pem",
        "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    ] {
        if let Ok(pem) = fs::read(path) {
            add_pem(&mut roots, &pem);
            break;
        }
    }
    #[cfg(target_os = "macos")]
    if std::env::var_os("SSL_CERT_FILE").is_none() && std::env::var_os("SSL_CERT_DIR").is_none() {
        roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    }
    roots
});
type Pair = [[u8; 32]; 2];
static CACHE: Mutex<VecDeque<(Pair, Arc<RootCertStore>)>> = Mutex::new(VecDeque::new());
/// Trust exactly the bytes hashed here. CA rotations need not change size, inode or mtime.
pub fn trusted_roots(env: &WorktreeEnv) -> Arc<RootCertStore> {
    let files = ["NODE_EXTRA_CA_CERTS", "SSL_CERT_FILE"].map(|key| {
        env.vars()
            .get(OsStr::new(key))
            .filter(|p| !p.is_empty())
            .and_then(|p| fs::read(env.root().join(p)).ok())
            .unwrap_or_default()
    });
    let key = files.each_ref().map(|pem| Sha256::digest(pem).into());
    let mut cache = CACHE.lock().unwrap();
    if let Some((_, roots)) = cache.iter().find(|(k, _)| *k == key) {
        return roots.clone();
    }
    let mut roots = SYSTEM.clone();
    for bytes in files {
        add_pem(&mut roots, &bytes);
    }
    let roots = Arc::new(roots);
    if cache.len() == 8 {
        cache.pop_front();
    }
    cache.push_back((key, roots.clone()));
    roots
}
