# propagation-actix

Give each trusted Actix Web request its own scope with W3C Baggage and Trace Context. Use Rust 1.95 or later.

```sh
cargo add propagation-actix actix-web
```

```rust
use actix_web::App;
use propagation_actix::server;

let internal = App::new().wrap(server());
```

Enable the `awc` feature for outgoing propagation. Build each client inside its worker with `propagation_actix::client().build()`. Automatic redirects are disabled. To configure your own client, use `awc::Client::builder().disable_redirects().wrap(propagation_actix::ClientPropagation::default()).finish()`.

Both protocols are enabled by default. Use `.baggage(false)` or `.trace_context(false)` to let another middleware handle that protocol.
