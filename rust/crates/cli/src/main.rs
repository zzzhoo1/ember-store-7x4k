use clap::{Parser, Subcommand};
use anyhow::{Result, Context};
use reqwest::Client;

#[derive(Parser)]
#[command(name = "vaults3-cli", about = "VaultS3 CLI", version)]
struct Cli {
    #[arg(long, env = "VAULTS3_ENDPOINT", default_value = "http://localhost:9000")]
    endpoint: String,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show server info and storage capacity
    Info,
    /// Bucket operations
    Bucket {
        #[command(subcommand)]
        action: BucketCmd,
    },
    /// Object operations
    Object {
        #[command(subcommand)]
        action: ObjectCmd,
    },
}

#[derive(Subcommand)]
enum BucketCmd {
    /// List all buckets
    List,
    /// Create a bucket
    Create { name: String },
    /// Delete a bucket
    Delete { name: String },
    /// Show bucket info
    Info { name: String },
}

#[derive(Subcommand)]
enum ObjectCmd {
    /// List objects in a bucket
    Ls {
        bucket: String,
        #[arg(long, default_value = "")]
        prefix: String,
    },
    /// Upload a file
    Put { bucket: String, key: String, file: String },
    /// Download a file
    Get { bucket: String, key: String, output: String },
    /// Delete an object
    Rm  { bucket: String, key: String },
    /// Generate a presigned URL
    Presign {
        bucket: String, key: String,
        #[arg(long, default_value = "3600")]
        expires: u64,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli  = Cli::parse();
    let http = Client::new();
    let ep   = cli.endpoint.trim_end_matches('/');

    match cli.command {
        Commands::Info => {
            let resp = http.get(format!("{ep}/health")).send().await?;
            let body: serde_json::Value = resp.json().await?;
            println!("Server: {ep}");
            println!("Status: {}", body["status"].as_str().unwrap_or("?"));
            println!("Uptime: {}", body["uptime"].as_str().unwrap_or("?"));
        }

        Commands::Bucket { action } => match action {
            BucketCmd::List => {
                let resp = http.get(format!("{ep}/")).send().await?;
                let text = resp.text().await?;
                // Extract <Name>...</Name> tags
                let names = extract_tags(&text, "Name");
                if names.is_empty() {
                    println!("(no buckets)");
                } else {
                    for n in names { println!("  {n}"); }
                }
            }
            BucketCmd::Create { name } => {
                let resp = http.put(format!("{ep}/{name}")).send().await?;
                if resp.status().is_success() {
                    println!("✅ Bucket '{name}' created");
                } else {
                    println!("❌ {} {}", resp.status(), resp.text().await?);
                }
            }
            BucketCmd::Delete { name } => {
                let resp = http.delete(format!("{ep}/{name}")).send().await?;
                if resp.status().is_success() {
                    println!("✅ Bucket '{name}' deleted");
                } else {
                    println!("❌ {}", resp.status());
                }
            }
            BucketCmd::Info { name } => {
                let resp = http.head(format!("{ep}/{name}")).send().await?;
                println!("Bucket: {name}");
                println!("Status: {}", resp.status());
            }
        },

        Commands::Object { action } => match action {
            ObjectCmd::Ls { bucket, prefix } => {
                let url = format!("{ep}/{bucket}?list-type=2&prefix={prefix}");
                let resp = http.get(url).send().await?;
                let text = resp.text().await?;
                let keys = extract_tags(&text, "Key");
                let sizes = extract_tags(&text, "Size");
                if keys.is_empty() {
                    println!("(empty)");
                } else {
                    for (k, s) in keys.iter().zip(sizes.iter().chain(std::iter::repeat(&String::from("?")))) {
                        println!("  {:>10}  {k}", s);
                    }
                }
            }
            ObjectCmd::Put { bucket, key, file } => {
                let data = tokio::fs::read(&file).await
                    .with_context(|| format!("reading {file}"))?;
                let mime = mime_guess(&file);
                let resp = http.put(format!("{ep}/{bucket}/{key}"))
                    .header("content-type", mime)
                    .body(data)
                    .send().await?;
                if resp.status().is_success() {
                    println!("✅ Uploaded {file} → {bucket}/{key}");
                } else {
                    println!("❌ {} {}", resp.status(), resp.text().await?);
                }
            }
            ObjectCmd::Get { bucket, key, output } => {
                let resp = http.get(format!("{ep}/{bucket}/{key}")).send().await?;
                if resp.status().is_success() {
                    let bytes = resp.bytes().await?;
                    tokio::fs::write(&output, &bytes).await?;
                    println!("✅ Downloaded {bucket}/{key} → {output} ({} bytes)", bytes.len());
                } else {
                    println!("❌ {}", resp.status());
                }
            }
            ObjectCmd::Rm { bucket, key } => {
                let resp = http.delete(format!("{ep}/{bucket}/{key}")).send().await?;
                if resp.status().is_success() {
                    println!("✅ Deleted {bucket}/{key}");
                } else {
                    println!("❌ {}", resp.status());
                }
            }
            ObjectCmd::Presign { bucket, key, expires } => {
                // TODO: generate SigV4 presigned URL client-side
                println!("Presigned URL (expires {expires}s):");
                println!("{ep}/{bucket}/{key}?X-Amz-Expires={expires}&X-Amz-Signature=TODO");
            }
        },
    }
    Ok(())
}

fn extract_tags(xml: &str, tag: &str) -> Vec<String> {
    let open  = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(s) = rest.find(&open) {
        let start = s + open.len();
        if let Some(e) = rest[start..].find(&close) {
            out.push(rest[start..start+e].to_string());
            rest = &rest[start+e+close.len()..];
        } else { break; }
    }
    out
}

fn mime_guess(file: &str) -> &'static str {
    match file.rsplit('.').next().unwrap_or("") {
        "json"             => "application/json",
        "xml"              => "application/xml",
        "html" | "htm"     => "text/html",
        "css"              => "text/css",
        "js"               => "application/javascript",
        "png"              => "image/png",
        "jpg" | "jpeg"     => "image/jpeg",
        "gif"              => "image/gif",
        "svg"              => "image/svg+xml",
        "pdf"              => "application/pdf",
        "txt" | "md"       => "text/plain",
        "gz"               => "application/gzip",
        "zip"              => "application/zip",
        _                  => "application/octet-stream",
    }
}
