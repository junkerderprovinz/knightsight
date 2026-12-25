//! MCP server for the window or region shared through KnightSight. On the same machine it
//! talks to the panel over a named pipe or the loopback port, and through an SSH tunnel when
//! the panel runs on another one.

mod link;
mod pinboard;
mod tools;

use rmcp::ServiceExt;

use crate::link::{Link, Picker, local_endpoint};
use crate::tools::KnightSight;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = KnightSight::new(Link::new(local_endpoint(), Picker::from_env()));
    server.serve(rmcp::transport::stdio()).await?.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests;
