//! kotobax-engine binary entry point.
//!
//! Phase 1: loads a tiny built-in dictionary, demonstrates a conversion query,
//! and logs the result. Later phases attach the shared-memory ring buffer to
//! the broker and the ONNX neural verifier.

use kotobax_engine::{ClassicEngine, WordValue};
use tracing_subscriber::EnvFilter;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    tracing::info!(
        protocol = kotobax_ipc::PROTOCOL_VERSION,
        "kotobax-engine starting (Phase 1 skeleton)"
    );

    // Built-in demo dictionary so the binary does something observable.
    let engine = ClassicEngine::from_entries(vec![
        ("きょう".into(), WordValue { surface: "今日".into(), pos_id: 1, cost: 100 }),
        ("てんき".into(), WordValue { surface: "天気".into(), pos_id: 5, cost: 150 }),
    ]);

    if let Some(v) = engine.lookup("きょう") {
        tracing::info!(reading = "きょう", surface = %v.surface, "classic lookup ok");
    }
    tracing::info!(vocab = engine.vocab_size(), "engine ready");
    Ok(())
}
