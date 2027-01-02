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
#![doc = include_str!("../README.md")]

use http::Extensions;
use http::HeaderValue;
use propagation::Protocols;
use reqwest_middleware::ClientWithMiddleware;
use reqwest_middleware::Middleware;
use reqwest_middleware::Next;
use reqwest_middleware::Result;
use reqwest_middleware::reqwest;
use reqwest_middleware::reqwest::Request;
use reqwest_middleware::reqwest::Response;
use reqwest_middleware::reqwest::redirect::Policy;
use scopes::Scope;

/// Configures a client for trusted destinations with both protocols enabled.
///
/// ```rust
/// let client = propagation_reqwest::client().trace_context(false).build()?;
/// # Ok::<(), reqwest::Error>(())
/// ```
pub fn client() -> ClientPropagation {
    ClientPropagation::default()
}

/// Injects W3C headers after preceding middleware has run. When building the
/// client yourself, disable redirects or limit them to the same origin.
///
/// ```rust
/// use reqwest_middleware::ClientBuilder;
///
/// let http = reqwest::Client::builder()
///     .redirect(reqwest::redirect::Policy::none())
///     .build()?;
/// let client = ClientBuilder::new(http)
///     .with(propagation_reqwest::client())
///     .build();
/// # Ok::<(), reqwest::Error>(())
/// ```
#[derive(Clone, Copy, Default)]
pub struct ClientPropagation {
    protocols: Protocols,
}
impl ClientPropagation {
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

    /// Builds a client that follows same-origin redirects up to reqwest's default
    /// limit and returns the 3xx response when the origin changes.
    ///
    /// # Errors
    ///
    /// Returns the reqwest error if client initialization fails.
    pub fn build(self) -> std::result::Result<ClientWithMiddleware, reqwest::Error> {
        let policy = Policy::custom(|attempt| {
            if attempt
                .previous()
                .first()
                .is_some_and(|url| url.origin() == attempt.url().origin())
            {
                Policy::default().redirect(attempt)
            } else {
                attempt.stop()
            }
        });
        let client = reqwest::Client::builder().redirect(policy).build()?;
        Ok(reqwest_middleware::ClientBuilder::new(client)
            .with(self)
            .build())
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Middleware for ClientPropagation {
    async fn handle(
        &self,
        mut request: Request,
        extensions: &mut Extensions,
        next: Next<'_>,
    ) -> Result<Response> {
        {
            let scope = Scope::current();
            let headers = request.headers_mut();
            let values =
                |name: &'static str| headers.get_all(name).into_iter().map(HeaderValue::as_bytes);
            let headers_to_send = self.protocols.inject(&scope, values);
            for (name, raw) in headers_to_send {
                let mut value = HeaderValue::try_from(raw.as_ref()).unwrap();
                value.set_sensitive(name != "traceparent");
                headers.insert(name, value);
            }
        }
        next.run(request, extensions).await
    }
}
