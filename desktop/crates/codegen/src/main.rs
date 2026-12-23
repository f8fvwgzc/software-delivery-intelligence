//! `cargo run -p sdi-client-codegen [-- --check]`: writes `crates/client/src/{models,api}.rs`, or
//! with `--check` fails when they are not what the contract gives.

use std::path::Path;
use std::process::Command;

use anyhow::{Context as _, Result, bail};

fn main() -> Result<()> {
    let check = std::env::args().any(|a| a == "--check");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let contract = root.join("contracts/openapi.json");
    let openapi = std::fs::read_to_string(&contract).with_context(|| format!("reading {}", contract.display()))?;
    let generated = sdi_client_codegen::generate(&openapi)?;
    let client = root.join("desktop/crates/client/src");
    for (name, text) in [("models.rs", generated.models), ("api.rs", generated.api)] {
        let path = client.join(name);
        let text = formatted(&text)?;
        if check {
            if std::fs::read_to_string(&path).unwrap_or_default() != text {
                bail!(
                    "{} does not match contracts/openapi.json: run scripts/api-contract.sh",
                    path.display()
                );
            }
        } else {
            std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
            println!("wrote {}", path.display());
        }
    }
    Ok(())
}

/// The text as `cargo fmt` leaves it.
fn formatted(text: &str) -> Result<String> {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut rustfmt = Command::new("rustfmt")
        .args(["--edition", "2024", "--config", "max_width=120", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("rustfmt is not installed")?;
    // A thread writes: rustfmt may answer before it has read everything.
    let mut stdin = rustfmt.stdin.take().context("rustfmt has no stdin")?;
    let text = text.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(text.as_bytes()));
    let output = rustfmt.wait_with_output()?;
    let _ = writer.join();
    if !output.status.success() {
        bail!("rustfmt refused the generated code");
    }
    Ok(String::from_utf8(output.stdout)?)
}
