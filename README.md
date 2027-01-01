# Propagation

Carry W3C Baggage and Trace Context across trusted Rust services without creating spans. [Tower](tower), [Actix](actix), [Poem](poem) and [Reqwest](reqwest) use the same [scope bindings](https://github.com/monotelemetry/scopes). Custom transports can use [propagation](propagation) directly.

Both protocols are enabled by default. If a tracing library handles Trace Context, disable it on both sides of the service.

```rust
let incoming = propagation_tower::server_layer().trace_context(false);
let outgoing = propagation_reqwest::client(reqwest::Client::builder())
    .trace_context(false)
    .build()?;
```

Incoming Baggage fills missing local fields. Outgoing Baggage preserves existing members. A missing or invalid incoming parent clears inherited trace state. Either existing trace header prevents writing the outgoing pair. Disabling a protocol leaves its scope bindings and headers untouched.

Use one version of each protocol crate and of `scopes` throughout the application. Different versions can use independent keys.
