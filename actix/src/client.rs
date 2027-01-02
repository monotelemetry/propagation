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

use actix_http::RequestHeadType;
use actix_http::header::HeaderMap;
use actix_http::header::HeaderName;
use actix_http::header::HeaderValue;
use actix_service::Service;
use awc::ConnectRequest;
use propagation::Protocols;
use scopes::Scope;

/// Injects W3C headers when an awc request runs. Disable redirects on the builder
/// so a redirect cannot forward these headers to a different origin.
///
/// ```rust
/// let client = awc::Client::builder()
///     .timeout(std::time::Duration::from_secs(5))
///     .disable_redirects()
///     .wrap(propagation_actix::ClientPropagation::default())
///     .finish();
/// ```
#[derive(Default)]
pub struct ClientPropagation<S = ()> {
    inner: S,
    protocols: Protocols,
}

impl<S: Service<ConnectRequest>> awc::middleware::Transform<S, ConnectRequest>
    for ClientPropagation
{
    type Transform = ClientPropagation<S>;

    fn new_transform(self, service: S) -> Self::Transform {
        ClientPropagation {
            inner: service,
            protocols: self.protocols,
        }
    }
}

impl<S: Service<ConnectRequest>> Service<ConnectRequest> for ClientPropagation<S> {
    type Response = S::Response;
    type Error = S::Error;
    type Future = S::Future;

    actix_service::forward_ready!(inner);

    fn call(&self, mut req: ConnectRequest) -> Self::Future {
        let (headers, frozen) = match &mut req {
            ConnectRequest::Client(RequestHeadType::Owned(head), ..)
            | ConnectRequest::Tunnel(head, _) => (head.headers_mut(), None),
            ConnectRequest::Client(RequestHeadType::Rc(head, extra), ..) => (
                extra.get_or_insert_with(HeaderMap::new),
                Some(head.headers()),
            ),
        };
        let scope = Scope::current();
        let existing = |name: &'static str| {
            let source = frozen
                .filter(|_| !headers.contains_key(name))
                .unwrap_or(headers);
            source.get_all(name)
        };
        let values = |name| existing(name).map(HeaderValue::as_bytes);
        let headers_to_send = self.protocols.inject(&scope, values);
        for (name, raw) in headers_to_send {
            let mut value = HeaderValue::try_from(raw.as_ref()).unwrap();
            value.set_sensitive(name != "traceparent");
            headers.insert(HeaderName::from_static(name), value);
        }
        self.inner.call(req)
    }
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
}

impl ClientPropagation {
    /// Builds a client with automatic redirects disabled.
    pub fn build(self) -> awc::Client {
        awc::Client::builder()
            .disable_redirects()
            .wrap(self)
            .finish()
    }
}
