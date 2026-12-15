//! Official Rust SDK for the [KmerHosting API](https://api.kmerhosting.com/docs).
//!
//! Everything a customer can do in the KmerHosting Dashboard for their own account can be done
//! through the API: account, support, billing and credit recharges, Domains, Email Hosting, Shared
//! Hosting, LXC servers, the partner and reseller program and the affiliate program. Each operation
//! has a name (`support.tickets.create`) and is listed by [`operations()`] with its scope, path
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

mod client;
mod error;
pub mod operations;

pub use client::{Args, Client, ClientBuilder, DEFAULT_BASE_URL, RawResponse};
pub use error::{Error, Result};
pub use operations::{Field, Operation, by_tag, find, operations};
