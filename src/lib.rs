//! Official Rust SDK for the [KmerHosting API](https://api.kmerhosting.com/docs).
//!
//! Manage your KmerHosting services from Rust: domains, DNS, email, hosting, VPS, billing and
//! support. Some actions stay in the Dashboard on purpose. The client calls every operation of the
//! API by name (`support.tickets.create`); [`operations()`] lists each one with its scope, path
//! parameters and fields.
//!
//! ```no_run
//! # async fn run() -> kmerhosting::Result<()> {
//! use kmerhosting::{Args, Client};
//! use serde_json::json;
//!
//! let client = Client::from_env()?; // KMERHOSTING_API_KEY
//! let services = client.call("services.list", Args::new()).await?;
//! let metrics = client
//!     .call("lxc.instances.metrics", Args::new().param("serviceId", "8c1f...").query("hours", 24))
//!     .await?;
//! // A change gets an Idempotency-Key; reuse one to retry safely.
//! client
//!     .call(
//!         "domains.renewals.create",
//!         Args::new().body(json!({ "domainId": "..." })).idempotency_key("renew-example-2027"),
//!     )
//!     .await?;
//! # Ok(()) }
//! ```
//!
//! Purchases, renewals, upgrades and extra storage are paid from account credit and need the
//! `orders:write` scope, which an API key may use only from its allowed IPv4 addresses. Credit is
//! added with a CamerPay or NotchPay recharge (`billing.recharges.create`) that the customer
//! confirms on the payment page.
//!
//! Free hosting and a Free VPS are claimed in the Dashboard: the API refuses that with `403`
//! `free_plan_dashboard_only` and only reads them. Some operations have a quota per account; past
//! it the API answers `429` `operation_quota_exceeded`, and [`Error::Api`] carries the
//! `Retry-After` seconds in `retry_after`.

mod client;
mod error;
pub mod operations;

pub use client::{Args, Client, ClientBuilder, DEFAULT_BASE_URL, RawResponse};
pub use error::{Error, Result};
pub use operations::{Field, Operation, by_tag, find, operations};
