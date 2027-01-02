<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/logo-inline-white.png">
  <img src=".github/assets/logo-inline-blue.png" alt="KmerHosting" height="56">
</picture>

# KmerHosting Rust SDK

**Every operation of the KmerHosting API, from Rust.**

[![CI](https://github.com/KmerHosting/rust-sdk/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/KmerHosting/rust-sdk/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange.svg?logo=rust)](https://www.rust-lang.org)
[![Ubuntu 24.04](https://img.shields.io/badge/CI-Ubuntu%2024.04-e95420.svg?logo=ubuntu&logoColor=white)](.github/workflows/ci.yml)

[API reference](https://api.kmerhosting.com/docs) · [Operations](src/operations.json)

</div>

---

The official Rust client for the [KmerHosting API](https://api.kmerhosting.com/docs). Manage your
KmerHosting services from Rust: domains, DNS, email, hosting, VPS, billing and support. Some actions
stay in the Dashboard on purpose. The client calls every operation of the API by name (240
operations).

## Install

```toml
[dependencies]
kmerhosting = { git = "https://github.com/KmerHosting/rust-sdk", tag = "v0.2.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
serde_json = "1"
```

## Use

Create an API key in the Dashboard (Settings, API keys) with the scopes you need, then:

```rust
use kmerhosting::{Args, Client};
use serde_json::json;

#[tokio::main]
async fn main() -> kmerhosting::Result<()> {
    let client = Client::from_env()?; // KMERHOSTING_API_KEY, optional KMERHOSTING_BASE_URL

    let services = client.call("services.list", Args::new()).await?;
    let instance = client
        .call("lxc.instances.read", Args::new().param("serviceId", "8c1f0d4e-..."))
        .await?;
    let ticket = client
        .call("support.tickets.create", Args::new().body(json!({ "recipient": "support@kmerhosting.com", "subject": "DNS", "message": "Hello" })))
        .await?;
    Ok(())
}
```

Every operation has a name, listed with its method, path, scope and fields:

```rust
for op in kmerhosting::by_tag("billing") {
    println!("{} {} {} ({:?})", op.name, op.method, op.path, op.scope);
}
```

The full list is in [`src/operations.json`](src/operations.json) and in the API reference at
<https://api.kmerhosting.com/docs>. The operation's `operationId` works as a name too.

## Changes, purchases and recharges

- **Idempotency:** a change (`write: true`) is sent with an `Idempotency-Key`. The SDK makes one unless you pass your
  own with `Args::idempotency_key`; reuse your key to retry safely, the API answers it once.
- **Purchases:** purchases, renewals, upgrades and extra storage are paid from the account credit and need the
  `orders:write` scope, which an API key may use only from its allowed IPv4 addresses.
  `Operation::spends_credit` tells them apart.
- **Recharges:** credit is added with `billing.recharges.create` and a CamerPay or NotchPay gateway (`camerpay`,
  `paypal`, `notchpay`, `camerpay_momo`). The answer holds the payment link; the customer confirms
  the payment there.
- **Pending orders:** a Shared Hosting purchase or a domain registration or transfer made in the
  Dashboard without enough credit waits 14 days as a pending order. `billing.orders.list` gives each
  one with its payment link; `billing.orders.pay` pays one from the account credit (`orders:write`).
- **Failed recharges:** `billing.recharges.list` shows them, `billing.recharges.create` with
  `retryOf` retries them, and `billing.recharges.abandon` marks them abandoned.
- **Account security:** the password, two-step sign-in, sessions, API keys and account deletion stay
  in the Dashboard.

## Limits

The API is made for managing your services, not for automating sign-ups or promotions, so some
actions stay in the Dashboard:

- **Free plans:** free hosting and a Free VPS are claimed in the Dashboard. A call that would claim
  one is refused with `403` and the code `free_plan_dashboard_only`. Through the API, free hosting
  and a Free VPS can be read but not changed.
- **Quotas:** some operations may be called only a few times per account in a given period. Past
  that the API answers `429` with the code `operation_quota_exceeded` and a `Retry-After` header;
  the error's `retry_after` gives the seconds to wait.

```rust
match client.call("lxc.usage", Args::new()).await {
    Ok(usage) => println!("{usage:#}"),
    Err(error) if error.code() == Some("operation_quota_exceeded") => {
        println!("try again in {} seconds", error.retry_after().unwrap_or(60));
    }
    Err(error) => return Err(error),
}
```

## Errors

An API error is `Error::Api` with the HTTP status, the API's `code` (for example `insufficient_scope`,
`source_ipv4_not_allowed`, `insufficient_credit`, `free_plan_dashboard_only` or
`operation_quota_exceeded`), its message, the request id and, on a `429`, `retry_after` (the
`Retry-After` header, in seconds). A missing path parameter or required field is refused before anything is sent.

## Files

`call_raw` returns the answer as it came, for example the PDF of `billing.documents.pdf`.

## Development

```sh
cargo test
python3 -I scripts/sync-operations.py https://api.kmerhosting.com/openapi.json src/operations.json
```

The second command refreshes the operation table from the API's OpenAPI document. The Operations
workflow runs it every Monday and fails when the table is out of date. Releases are prepared by
Release Please from Conventional Commits.

## License

Apache-2.0
