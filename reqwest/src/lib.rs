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

/// Wraps a `reqwest::ClientBuilder` with Baggage and Trace Context propagation.
/// Call [`ClientBuilder::build`] to initialize the client.
///
/// ```rust
/// let builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(5));
/// let client = propagation_reqwest::client(builder).build()?;
/// # Ok::<(), reqwest::Error>(())
/// ```
pub fn client(builder: reqwest::ClientBuilder) -> ClientBuilder {
    ClientBuilder {
        builder,
        middleware: ClientPropagation::default(),
    }
}

/// Configures a client for trusted destinations.
pub struct ClientBuilder {
    builder: reqwest::ClientBuilder,
    middleware: ClientPropagation,
}

impl ClientBuilder {
    /// Enables or disables W3C Baggage. Enabled by default.
    pub fn baggage(mut self, enabled: bool) -> Self {
        self.middleware.protocols.baggage = enabled;
        self
    }

    /// Enables or disables W3C Trace Context. Enabled by default.
    pub fn trace_context(mut self, enabled: bool) -> Self {
        self.middleware.protocols.trace_context = enabled;
        self
    }

    /// Builds the client. When either protocol is enabled, the client follows only
    /// same-origin redirects. Disabling both preserves the original redirect policy.
    ///
    /// # Errors
    ///
    /// Returns the reqwest error if client initialization fails.
    pub fn build(self) -> std::result::Result<ClientWithMiddleware, reqwest::Error> {
        let builder = self.builder;
        if !self.middleware.protocols.trace_context && !self.middleware.protocols.baggage {
            return Ok(reqwest_middleware::ClientBuilder::new(builder.build()?).build());
        }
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
        let client = builder.redirect(policy).build()?;
        Ok(reqwest_middleware::ClientBuilder::new(client)
            .with(self.middleware)
            .build())
    }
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
///     .with(propagation_reqwest::ClientPropagation::default())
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
        self.protocols.baggage = enabled;
        self
    }

    /// Enables or disables W3C Trace Context. Enabled by default.
    pub fn trace_context(mut self, enabled: bool) -> Self {
        self.protocols.trace_context = enabled;
        self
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
