//! kotobax-broker: IPC router and process lifecycle manager.
//!
//! Phase 1 scope: a minimal, correct skeleton that:
//!   * starts a tracing subscriber,
//!   * defines the broker's responsibility (route TIP <-> engine, restart the
//!     engine within 200 ms on crash),
//!   * provides a unit-tested request-id correlation table that the async
//!     router will use in later phases.
//!
//! The real transport (Windows Named Pipe with a session-restricted ACL) is
//! implemented in `transport_windows.rs` behind `#[cfg(windows)]`; on Linux a
//! Unix-socket shim is used so the routing logic can be exercised in CI.

mod correlation;

use tracing_subscriber::EnvFilter;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    tracing::info!(
        protocol = kotobax_ipc::PROTOCOL_VERSION,
        "kotobax-broker starting (Phase 1 skeleton)"
    );

    // Phase 1: no event loop yet. Later phases spawn the tokio runtime,
    // accept the TIP pipe connection, and supervise the engine subprocess.
    tracing::info!("broker initialized; awaiting Phase 2 transport wiring");
    Ok(())
}
