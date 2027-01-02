// Copyright 2026 MonoTelemetry Developers
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

#![cfg_attr(docsrs, feature(doc_cfg))]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
#![cfg_attr(feature = "actix-web", doc = include_str!("../README.md"))]
#![cfg_attr(
    not(feature = "actix-web"),
    doc = "W3C propagation for trusted Actix services. Enable `awc` for clients or `actix-web` for servers."
)]

#[cfg(feature = "actix-web")]
mod server;
#[cfg(feature = "actix-web")]
pub use self::server::Actix;
#[cfg(feature = "actix-web")]
pub use self::server::ActixResponseFuture;
#[cfg(feature = "actix-web")]
pub use self::server::ScopedBody;

#[cfg(feature = "awc")]
mod client;
#[cfg(feature = "awc")]
pub use self::client::ClientPropagation;

#[cfg(feature = "actix-web")]
/// Adds missing Baggage fields to the current scope for each inbound request.
/// Local fields take precedence. Incoming trace headers replace the inherited trace.
///
/// ```rust
/// let middleware = propagation_actix::server();
/// ```
pub fn server() -> Propagator {
    Propagator::default()
}

#[cfg(feature = "actix-web")]
/// Actix middleware for trusted routes.
///
/// ```rust
/// use propagation_actix::Propagator;
/// use propagation_actix::server;
///
/// let middleware: Propagator = server();
/// ```
#[derive(Clone, Copy, Default)]
pub struct Propagator {
    protocols: propagation::Protocols,
}
#[cfg(feature = "actix-web")]
impl Propagator {
    /// Enables or disables W3C Baggage. Enabled by default.
    pub fn baggage(mut self, enabled: bool) -> Self {
        self.protocols = self.protocols.baggage(enabled);
        self
    }
    /// Enables or disables W3C Trace Context. Enabled by default.
    pub fn trace_context(mut self, enabled: bool) -> Self {
        self.protocols = self.protocols.trace_context(enabled);
        self
    }
}

/// Call [`ClientPropagation::build`] inside the Actix worker to create a client with
/// redirects disabled. If you pass this middleware to `wrap` instead, call
/// `disable_redirects` on the awc builder yourself.
///
/// ```rust
/// async fn fetch() {
///     let client = propagation_actix::client().build();
///     let request = client.get("https://files.internal/uploads");
/// }
/// ```
#[cfg(feature = "awc")]
pub fn client() -> ClientPropagation {
    ClientPropagation::default()
}
