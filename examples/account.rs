//! Prints the account, its services and the operations of one tag.
//!
//! `KMERHOSTING_API_KEY=kh_live_... cargo run --example account -- billing`

use kmerhosting::{Args, Client};

#[tokio::main]
async fn main() -> kmerhosting::Result<()> {
    let client = Client::from_env()?;
    let account = client.call("account.read", Args::new()).await?;
    println!("{account:#}");
    let services = client.call("services.list", Args::new()).await?;
    println!("{services:#}");
    let tag = std::env::args().nth(1).unwrap_or_else(|| "billing".into());
    for op in kmerhosting::by_tag(&tag) {
        println!(
            "{:<40} {:<6} {}  ({})",
            op.name,
            op.method,
            op.path,
            op.scope.as_deref().unwrap_or("public")
        );
    }
    Ok(())
}
