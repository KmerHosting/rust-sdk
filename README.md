# KmerHosting Rust SDK

[![CI](https://github.com/KmerHosting/rust-sdk/actions/workflows/ci.yml/badge.svg)](https://github.com/KmerHosting/rust-sdk/actions/workflows/ci.yml)

The official Rust client for the [KmerHosting API](https://api.kmerhosting.com/docs). Everything a
customer can do in the KmerHosting Dashboard for their own account can be done with it: account,
support, billing and credit recharges, Domains, Email Hosting, Shared Hosting, LXC servers, the
partner and reseller program and the affiliate program (231 operations).

## Install

```toml
[dependencies]
kmerhosting = { git = "https://github.com/KmerHosting/rust-sdk", tag = "v0.1.0" }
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
        .call("support.tickets.create", Args::new().body(json!({ "subject": "DNS", "message": "Hello" })))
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

- A change (`write: true`) is sent with an `Idempotency-Key`. The SDK makes one unless you pass your
  own with `Args::idempotency_key`; reuse your key to retry safely, the API answers it once.
- Purchases, renewals, upgrades and extra storage are paid from the account credit and need the
  `orders:write` scope, which an API key may use only from its allowed IPv4 addresses.
  `Operation::spends_credit` tells them apart.
- Credit is added with `billing.recharges.create` and a CamerPay or NotchPay gateway (`camerpay`,
  `paypal`, `notchpay`, `camerpay_momo`). The answer holds the payment link; the customer confirms
  the payment there.
- Account security (password, two-step sign-in, sessions, API keys, account deletion) stays in the
  Dashboard.

## Errors

An API error is `Error::Api` with the HTTP status, the API's `code` (for example `insufficient_scope`,
`source_ipv4_not_allowed` or `insufficient_credit`), its message, the request id and, on a `429`,
`retry_after`. A missing path parameter or required field is refused before anything is sent.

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
