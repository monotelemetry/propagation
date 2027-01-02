# propagation-reqwest

Forward W3C Baggage and incoming Trace Context on requests to trusted services. Use a separate client for destinations that should never receive those fields.

```sh
cargo add propagation-reqwest reqwest@0.13
```

```rust
use propagation_reqwest::client;

async fn upload_status() -> Result<reqwest::StatusCode, Box<dyn std::error::Error>> {
    let client = client().build()?;
    let response = client.get("https://files.internal/uploads").send().await?;
    Ok(response.status())
}
```

Replace `files.internal` with your trusted service. The middleware reads the active scope when the request runs. The default client follows same-origin redirects and returns the 3xx response when the origin changes. For a custom client, disable redirects or restrict them to the same origin. Add `propagation_reqwest::client()` to your `reqwest-middleware` stack after tracing middleware. It preserves the underlying client’s redirect policy.

Both protocols are enabled by default. Use `.baggage(false)` or `.trace_context(false)` to let another middleware handle that protocol.
