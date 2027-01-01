# propagation-tower

Carry W3C Baggage and Trace Context through Tower services, including Axum and tonic. Enable extraction on trusted routes and injection on trusted clients independently.

```sh
cargo add propagation-tower tower
```

```rust
use propagation_tower::{client_layer, server_layer};
use tower::ServiceBuilder;

let inbound = ServiceBuilder::new().layer(server_layer());
let outbound = ServiceBuilder::new().layer(client_layer());
```

Place the client layer before any queue or task boundary so it can read the caller’s scope.

Both protocols are enabled by default. Use `.baggage(false)` or `.trace_context(false)` to let another middleware handle that protocol.
