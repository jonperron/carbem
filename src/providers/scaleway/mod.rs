pub mod client;
pub mod models;

// Limit export to what is necessary
pub use client::ScalewayProvider;
pub use models::{ScalewayConfig, ScalewayQueryConfig};
