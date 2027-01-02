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

use std::future::Future;
use std::pin::Pin;
use std::task::Context;
use std::task::Poll;
use std::task::ready;

use http::HeaderValue;
use http::Request;
use http::Response;
use http_body::Body;
use propagation::Protocols;
use scopes::Scope;
use scopes::Scoped;
use scopes::ScopedExt;
use tower_layer::Layer;
use tower_service::Service;

mod body;
pub use self::body::ScopedBody;

/// Adds missing Baggage fields to the current scope for each inbound request.
/// Local fields take precedence. Incoming trace headers replace the inherited trace.
///
/// ```rust
/// use tower::ServiceBuilder;
///
/// let services = ServiceBuilder::new().layer(propagation_tower::server_layer());
/// ```
pub fn server_layer() -> ServerLayer {
    ServerLayer::default()
}

/// Injects missing headers from the calling scope before dispatch. Place this layer before
/// buffering or moving requests to another task. The response keeps its original type.
///
/// ```rust
/// use tower::ServiceBuilder;
///
/// let services = ServiceBuilder::new().layer(propagation_tower::client_layer());
/// ```
pub fn client_layer() -> ClientLayer {
    ClientLayer::default()
}

impl ClientLayer {
    /// Merges missing Baggage fields from the current scope and preserves explicit trace headers.
    /// If the transport follows redirects, check each destination before forwarding headers.
    ///
    /// ```rust
    /// use baggage::Baggage;
    /// use http::Request;
    /// use scopes::Scope;
    ///
    /// let _file = Scope::bind(Baggage::from_iter([("file_id", "F42")]));
    /// let mut request = Request::new(());
    /// propagation_tower::client_layer().inject_request(&mut request);
    /// assert_eq!(request.headers()["baggage"], "file_id=F42");
    /// ```
    pub fn inject_request<B>(&self, request: &mut Request<B>) {
        let headers = request.headers_mut();
        let scope = Scope::current();
        let values =
            |name: &'static str| headers.get_all(name).into_iter().map(HeaderValue::as_bytes);
        let headers_to_send = self.protocols.inject(&scope, values);
        for (name, raw) in headers_to_send {
            let mut value = HeaderValue::try_from(raw.as_ref()).unwrap();
            value.set_sensitive(name != "traceparent");
            headers.insert(name, value);
        }
    }
}
/// Inbound context propagation for trusted services.
///
/// ```rust
/// let inbound: propagation_tower::ServerLayer = propagation_tower::server_layer();
/// ```
#[derive(Clone, Copy, Default)]
pub struct ServerLayer {
    protocols: Protocols,
}
impl ServerLayer {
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

impl<S> Layer<S> for ServerLayer {
    type Service = ServerService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        ServerService {
            inner,
            protocols: self.protocols,
        }
    }
}

/// Outbound context propagation for trusted destinations.
///
/// ```rust
/// let outbound: propagation_tower::ClientLayer = propagation_tower::client_layer();
/// ```
#[derive(Clone, Copy, Default)]
pub struct ClientLayer {
    protocols: Protocols,
}
impl ClientLayer {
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

impl<S> Layer<S> for ClientLayer {
    type Service = ClientService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        ClientService {
            inner,
            layer: *self,
        }
    }
}

/// A client service that injects headers and returns the inner future unchanged.
///
/// ```rust
/// use propagation_tower::ClientService;
/// use propagation_tower::client_layer;
/// use tower::Layer;
///
/// fn wrap<S>(service: S) -> ClientService<S> {
///     client_layer().layer(service)
/// }
/// ```
#[derive(Clone)]
pub struct ClientService<S> {
    inner: S,
    layer: ClientLayer,
}

impl<S, B> Service<Request<B>> for ClientService<S>
where
    S: Service<Request<B>>,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = S::Future;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, mut request: Request<B>) -> Self::Future {
        self.layer.inject_request(&mut request);
        self.inner.call(request)
    }
}

/// An inbound service that scopes the handler and response body to the request.
///
/// ```rust
/// use propagation_tower::ServerService;
/// use propagation_tower::server_layer;
/// use tower::Layer;
///
/// fn wrap<S>(service: S) -> ServerService<S> {
///     server_layer().layer(service)
/// }
/// ```
#[derive(Clone)]
pub struct ServerService<S> {
    inner: S,
    protocols: Protocols,
}

impl<S, B, R> Service<Request<B>> for ServerService<S>
where
    S: Service<Request<B>, Response = Response<R>>,
    R: Body,
{
    type Response = Response<ScopedBody<R>>;
    type Error = S::Error;
    type Future = ResponseFuture<S::Future>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request<B>) -> Self::Future {
        let headers = request.headers();
        let values =
            |name: &'static str| headers.get_all(name).into_iter().map(HeaderValue::as_bytes);
        let scope = self.protocols.receive(&Scope::current(), values);
        let _guard = scope.enter();
        ResponseFuture {
            inner: self.inner.call(request).in_scope(scope.clone()),
            scope,
        }
    }
}

pin_project_lite::pin_project! {
    /// A response future bound to a request scope.
    ///
    /// ```rust
    /// use propagation_tower::ResponseFuture;
    ///
    /// async fn response<F, T>(pending: ResponseFuture<F>) -> T
    /// where
    ///     ResponseFuture<F>: Future<Output = T>,
    /// {
    ///     pending.await
    /// }
    /// ```
    pub struct ResponseFuture<F> {
        #[pin]
        inner: Scoped<F>,
        scope: Scope,
    }
}

impl<F, B, E> Future for ResponseFuture<F>
where
    F: Future<Output = Result<Response<B>, E>>,
{
    type Output = Result<Response<ScopedBody<B>>, E>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();
        let response = ready!(this.inner.poll(cx))?;
        Poll::Ready(Ok(response.map(|body| ScopedBody::new(this.scope, body))))
    }
}
