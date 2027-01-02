# propagation-poem

Extract W3C Baggage and Trace Context for requests to a trusted Poem endpoint. Each request gets a separate scope. The middleware restores that scope whenever Poem polls or drops the response body, including after the handler returns.

```sh
cargo add propagation-poem poem
```

```rust
use propagation_poem::server;
use poem::{EndpointExt, Route};

let internal = Route::new().with(server());
```

Apply the middleware only to routes whose callers may supply context.

Both protocols are enabled by default. Use `.baggage(false)` or `.trace_context(false)` to let another middleware handle that protocol.
