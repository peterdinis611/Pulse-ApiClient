use pulse_mcp::serve;

#[tokio::main]
async fn main() {
    serve().await;
}
