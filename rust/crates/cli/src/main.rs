use clap::{Parser, Subcommand};
use anyhow::Result;

#[derive(Parser)]
#[command(name = "vaults3-cli", about = "VaultS3 CLI (Rust)", version)]
struct Cli {
    #[arg(long, env = "VAULTS3_ENDPOINT", default_value = "http://localhost:9000")]
    endpoint: String,
    #[arg(long, env = "VAULTS3_ACCESS_KEY")]
    access_key: Option<String>,
    #[arg(long, env = "VAULTS3_SECRET_KEY")]
    secret_key: Option<String>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Server info and storage capacity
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
    List,
    Create { name: String },
    Delete { name: String },
}

#[derive(Subcommand)]
enum ObjectCmd {
    Ls   { bucket: String },
    Put  { bucket: String, key: String, file: String },
    Get  { bucket: String, key: String, output: String },
    Rm   { bucket: String, key: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Info => {
            println!("Endpoint: {}", cli.endpoint);
            println!("TODO: GET /api/v1/system");
        }
        Commands::Bucket { action } => match action {
            BucketCmd::List          => println!("TODO: list buckets"),
            BucketCmd::Create { name } => println!("TODO: create bucket {name}"),
            BucketCmd::Delete { name } => println!("TODO: delete bucket {name}"),
        },
        Commands::Object { action } => match action {
            ObjectCmd::Ls  { bucket }            => println!("TODO: list {bucket}"),
            ObjectCmd::Put { bucket, key, file } => println!("TODO: put {file} → {bucket}/{key}"),
            ObjectCmd::Get { bucket, key, output } => println!("TODO: get {bucket}/{key} → {output}"),
            ObjectCmd::Rm  { bucket, key }       => println!("TODO: rm {bucket}/{key}"),
        },
    }
    Ok(())
}
