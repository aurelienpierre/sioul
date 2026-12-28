// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! How every HTTP request of Sioul checks a server's certificate
//! (`ureq_config`, which the door of every ureq agent sets: `http`): as
//! Sioul's mail checks it (`imap::tls_config`), so that a server the system
//! trusts is trusted for calendars, contacts and the sharing as for mail. A
//! Nextcloud signed by an authority of its own, installed in the system's
//! store, was refused by everything but mail until 28 December 2026: every
//! agent but the extensions' store checked with Mozilla's list alone.

/// The certificate check of every ureq agent: on Windows and macOS the
/// system's own verifier (rustls-platform-verifier, ureq's feature
/// `platform-verifier`: revocation, the system's distrust of a root it
/// still keeps, roots fetched on demand, intermediates a server leaves out);
/// elsewhere the system's certificates (`rustls_native_certs`: on Linux
/// and the BSDs its store, `SSL_CERT_FILE` and `SSL_CERT_DIR` when set; on
/// Android the folder `main.cpp` names), else Mozilla's (a system without
/// a store, such as a bare container). The system's certificates are read
/// again for each agent, a few milliseconds beside its requests: no copy is
/// kept for the process, so that each agent checks with the store as it is.
pub fn ureq_config() -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder().root_certs(roots()).build()
}

/// The system's own verifier, as mail's (`imap::checking`); should it not
/// start, the system's certificates, as elsewhere.
#[cfg(any(windows, target_os = "macos"))]
fn roots() -> ureq::tls::RootCerts {
    match rustls_platform_verifier::Verifier::new(std::sync::Arc::new(rustls::crypto::ring::default_provider())) {
        Ok(_) => ureq::tls::RootCerts::PlatformVerifier,
        Err(_) => system_roots(),
    }
}

/// Linux and the BSDs, where the platform verifier reads these same roots,
/// and Android, where it needs Java code Sioul does not ship.
#[cfg(not(any(windows, target_os = "macos")))]
fn roots() -> ureq::tls::RootCerts {
    system_roots()
}

/// The system's certificates, else Mozilla's (ureq's `WebPki`).
fn system_roots() -> ureq::tls::RootCerts {
    let found: Vec<ureq::tls::Certificate<'static>> = rustls_native_certs::load_native_certs().certs.iter().map(|der| ureq::tls::Certificate::from_der(der.as_ref()).to_owned()).collect();
    if found.is_empty() { ureq::tls::RootCerts::WebPki } else { ureq::tls::RootCerts::new_with_certs(&found) }
}
