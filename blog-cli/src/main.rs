use anyhow::Context;
use blog_client::{BlogClient, Transport};
use clap::{Parser, Subcommand};
use std::{fs, path::Path};

const TOKEN_FILE: &str = ".blog_token";

#[derive(Parser, Debug)]
#[command(name = "blog-cli", about = "CLI client for blog service")]
struct Cli {
    #[arg(long, global = true)]
    grpc: bool,

    #[arg(long, global = true)]
    server: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    Register {
        #[arg(long)]
        username: String,
        #[arg(long)]
        email: String,
        #[arg(long)]
        password: String,
    },
    Login {
        #[arg(long)]
        username: String,
        #[arg(long)]
        password: String,
    },
    Create {
        #[arg(long)]
        title: String,
        #[arg(long)]
        content: String,
    },
    Get {
        #[arg(long)]
        id: i64,
    },
    Update {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        content: Option<String>,
    },
    Delete {
        #[arg(long)]
        id: i64,
    },
    List {
        #[arg(long, default_value_t = 10)]
        limit: i64,
        #[arg(long, default_value_t = 0)]
        offset: i64,
    },
}

fn load_token() -> Option<String> {
    if !Path::new(TOKEN_FILE).exists() {
        return None;
    }
    fs::read_to_string(TOKEN_FILE)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn save_token(token: &str) -> anyhow::Result<()> {
    fs::write(TOKEN_FILE, token).context("failed to save token to .blog_token")
}

fn normalize_url(raw: &str) -> String {
    if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.to_owned()
    } else {
        format!("http://{}", raw)
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let cli = Cli::parse();

    let transport = if cli.grpc {
        let addr = cli
            .server
            .unwrap_or_else(|| "http://127.0.0.1:50051".to_owned());
        Transport::Grpc(normalize_url(&addr))
    } else {
        let addr = cli
            .server
            .unwrap_or_else(|| "http://127.0.0.1:8080".to_owned());
        Transport::Http(normalize_url(&addr))
    };

    let mut client = BlogClient::new(transport).await?;
    client.set_token(load_token());

    match cli.command {
        Commands::Register {
            username,
            email,
            password,
        } => {
            let auth = client.register(&username, &email, &password).await?;
            save_token(&auth.token)?;
            println!(
                "Registered user '{}' (id: {}). Token saved to {}",
                auth.user.username, auth.user.id, TOKEN_FILE
            );
        }
        Commands::Login { username, password } => {
            let auth = client.login(&username, &password).await?;
            save_token(&auth.token)?;
            println!(
                "Logged in as '{}' (id: {}). Token saved to {}",
                auth.user.username, auth.user.id, TOKEN_FILE
            );
        }
        Commands::Create { title, content } => {
            let post = client.create_post(&title, &content).await?;
            println!("Created post #{}: {}", post.id, post.title);
            println!("{}", post.content);
        }
        Commands::Get { id } => {
            let post = client.get_post(id).await?;
            println!("[#{}] {} (author_id: {})", post.id, post.title, post.author_id);
            println!("Created: {}", post.created_at);
            println!("Updated: {}", post.updated_at);
            println!("\n{}", post.content);
        }
        Commands::Update { id, title, content } => {
            if title.is_none() && content.is_none() {
                anyhow::bail!("provide at least --title or --content to update");
            }
            let current = client.get_post(id).await?;
            let new_title = title.unwrap_or(current.title);
            let new_content = content.unwrap_or(current.content);

            let post = client.update_post(id, &new_title, &new_content).await?;
            println!("Updated post #{}: {}", post.id, post.title);
            println!("{}", post.content);
        }
        Commands::Delete { id } => {
            client.delete_post(id).await?;
            println!("Deleted post #{}", id);
        }
        Commands::List { limit, offset } => {
            let resp = client.list_posts(limit, offset).await?;
            println!(
                "Posts (showing {} of {}, offset {}):",
                resp.posts.len(),
                resp.total,
                resp.offset
            );
            for post in resp.posts {
                println!("- [#{}] {} (author_id: {})", post.id, post.title, post.author_id);
            }
        }
    }

    Ok(())
}
