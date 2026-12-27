//! The operations of the KmerHosting API, read from its OpenAPI document.
//!
//! `operations.json` is written by `scripts/sync-operations.py` from
//! <https://api.kmerhosting.com/openapi.json>; CI checks that it is current.

use std::sync::LazyLock;

use serde::Deserialize;

/// A query parameter or a body field of an operation.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    /// JSON Schema type: `string`, `integer`, `number`, `boolean`, `array` or `object`.
    #[serde(rename = "type")]
    pub kind: String,
    pub required: bool,
}

/// One operation of the API.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Operation {
    /// The operation's name, for example `support.tickets.create`.
    pub name: String,
    /// The OpenAPI `operationId`, for example `post_v1_support_tickets`.
    pub id: String,
    pub method: String,
    /// The path, with `{parameter}` placeholders.
    pub path: String,
    /// The OpenAPI tag: `Account`, `Billing`, `Domains`, `LXC`...
    pub tag: String,
    pub summary: String,
    /// The scope the credential needs. `None` for public operations.
    pub scope: Option<String>,
    /// A change: it needs an `Idempotency-Key`, and a retry with the same key is answered once.
    pub write: bool,
    /// Served without an API key.
    pub public: bool,
    /// Path parameters, in order.
    pub params: Vec<String>,
    /// Query parameters of the base contract's reads.
    pub query: Vec<Field>,
    /// Body fields (or, for a `GET`, query members).
    pub fields: Vec<Field>,
}

impl Operation {
    /// Spends account credit: an order, a renewal, an upgrade or extra storage.
    pub fn spends_credit(&self) -> bool {
        self.scope.as_deref() == Some("orders:write")
    }
}

static OPERATIONS: LazyLock<Vec<Operation>> =
    LazyLock::new(|| serde_json::from_str(include_str!("operations.json")).expect("operations.json lists the operations"));

/// Every operation, in the order of the OpenAPI document.
pub fn operations() -> &'static [Operation] {
    &OPERATIONS
}

/// The operation with this name or `operationId`.
pub fn find(name: &str) -> Option<&'static Operation> {
    OPERATIONS.iter().find(|op| op.name == name || op.id == name)
}

/// The operations of one tag (`Billing`, `LXC`...), compared without case.
pub fn by_tag(tag: &str) -> impl Iterator<Item = &'static Operation> {
    let tag = tag.to_lowercase();
    OPERATIONS.iter().filter(move |op| op.tag.to_lowercase() == tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_known() {
        let mut names: Vec<_> = operations().iter().map(|op| op.name.as_str()).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total);
        assert!(total > 200);
        assert_eq!(find("support.tickets.create").unwrap().method, "POST");
        assert_eq!(find("get_v1_account").unwrap().name, "account.read");
        assert!(find("billing.recharges.create").unwrap().write);
        assert!(find("hosting.services.purchase").unwrap().spends_credit());
        assert!(by_tag("lxc").any(|op| op.name == "lxc.ssh_keys.add"));
        assert_eq!(find("lxc.usage").unwrap().path, "/v1/lxc/usage");
    }

    #[test]
    fn operations_kept_in_the_dashboard_are_not_listed() {
        for name in [
            "referral.attach",
            "support.tickets.rate",
            "billing.refunds.create",
            "partner.activate",
            "affiliate.payouts.request",
        ] {
            assert!(find(name).is_none(), "{name}");
        }
    }

    #[test]
    fn path_parameters_match_the_path() {
        for op in operations() {
            for param in &op.params {
                assert!(op.path.contains(&format!("{{{param}}}")), "{} {}", op.name, param);
            }
        }
    }
}
