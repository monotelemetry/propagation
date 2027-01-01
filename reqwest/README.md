# propagation-reqwest

Forward W3C Baggage and incoming Trace Context on requests to trusted services. Use a separate client for destinations that should never receive those fields.

```sh
cargo add propagation-reqwest reqwest@0.13
```

```rust
use propagation_reqwest::client;

async fn upload_status() -> Result<reqwest::StatusCode, Box<dyn std::error::Error>> {
    let client = client(reqwest::Client::builder()).build()?;
    let response = client.get("https://files.internal/uploads").send().await?;
    Ok(response.status())
}
```

Replace `files.internal` with your trusted service. The middleware reads the active scope when the request runs. The client follows only same-origin redirects. For a custom middleware stack, disable redirects on the underlying client and add `propagation_reqwest::ClientPropagation` after any tracing middleware.

Both protocols are enabled by default. Use `.baggage(false)` or `.trace_context(false)` to let another middleware handle that protocol.
