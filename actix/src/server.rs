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

use std::future::Future;
use std::future::Ready;
use std::future::ready;
use std::pin::Pin;
use std::task::Context;
use std::task::Poll;
use std::task::ready;

use actix_http::body::BodySize;
use actix_http::body::MessageBody;
use actix_web::dev::Service;
use actix_web::dev::ServiceRequest;
use actix_web::dev::ServiceResponse;
use actix_web::dev::Transform;
use actix_web::web::Bytes;
use propagation::Protocols;
use scopes::Scope;
use scopes::Scoped;
use scopes::ScopedExt;

use crate::Propagator;

/// An Actix service wrapped by [`Propagator`].
///
/// ```rust
/// use actix_web::App;
/// use propagation_actix::server;
///
/// let service = App::new().wrap(server());
/// ```
#[derive(Clone)]
pub struct Actix<S> {
    inner: S,
    protocols: Protocols,
}

impl<S, B> Transform<S, ServiceRequest> for Propagator
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>>,
    B: MessageBody,
{
    type Response = ServiceResponse<ScopedBody<B>>;
    type Error = S::Error;
    type InitError = ();
    type Transform = Actix<S>;
    type Future = Ready<Result<Self::Transform, Self::InitError>>;

    fn new_transform(&self, service: S) -> Self::Future {
        ready(Ok(Actix {
            inner: service,
            protocols: self.protocols,
        }))
    }
}

impl<S, B> Service<ServiceRequest> for Actix<S>
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>>,
    B: MessageBody,
{
    type Response = ServiceResponse<ScopedBody<B>>;
    type Error = S::Error;
    type Future = ActixResponseFuture<S::Future>;

    actix_web::dev::forward_ready!(inner);

    fn call(&self, req: ServiceRequest) -> Self::Future {
        let headers = req.headers();
        let values = |name: &'static str| headers.get_all(name).map(|v| v.as_bytes());
        let scope = self.protocols.receive(&Scope::current(), values);
        let _guard = scope.enter();
        ActixResponseFuture {
            inner: self.inner.call(req).in_scope(scope.clone()),
            scope,
        }
    }
}

pin_project_lite::pin_project! {
    /// A response future bound to a request scope.
    ///
    /// ```rust
    /// use propagation_actix::ActixResponseFuture;
    ///
    /// async fn response<F, T>(pending: ActixResponseFuture<F>) -> T
    /// where
    ///     ActixResponseFuture<F>: Future<Output = T>,
    /// {
    ///     pending.await
    /// }
    /// ```
    pub struct ActixResponseFuture<F> {
        #[pin]
        inner: Scoped<F>,
        scope: Scope,
    }
}

impl<F, B, E> Future for ActixResponseFuture<F>
where
    F: Future<Output = Result<ServiceResponse<B>, E>>,
{
    type Output = Result<ServiceResponse<ScopedBody<B>>, E>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();
        let response = ready!(this.inner.poll(cx))?;
        Poll::Ready(Ok(response.map_body(|_, body| ScopedBody {
            scope: this.scope.clone(),
            inner: Some(body),
        })))
    }
}

pin_project_lite::pin_project! {
    /// A response body polled and dropped in its request scope.
    ///
    /// ```rust
    /// use actix_web::body::{BodySize, MessageBody};
    /// use propagation_actix::ScopedBody;
    ///
    /// fn size<B: MessageBody>(body: &ScopedBody<B>) -> BodySize {
    ///     body.size()
    /// }
    /// ```
    pub struct ScopedBody<B> {
        scope: Scope,
        #[pin]
        inner: Option<B>,
    }

    impl<B> PinnedDrop for ScopedBody<B> {
        fn drop(this: Pin<&mut Self>) {
            let mut this = this.project();
            let _guard = this.scope.enter();
            this.inner.set(None);
        }
    }
}

impl<B: MessageBody> MessageBody for ScopedBody<B> {
    type Error = B::Error;

    fn size(&self) -> BodySize {
        let _guard = self.scope.enter();
        self.inner.as_ref().unwrap().size()
    }

    fn poll_next(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Bytes, Self::Error>>> {
        let this = self.project();
        let _guard = this.scope.enter();
        this.inner.as_pin_mut().unwrap().poll_next(cx)
    }
}
