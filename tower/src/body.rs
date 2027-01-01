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

use std::pin::Pin;
use std::task::Context;
use std::task::Poll;

use scopes::Scope;

pin_project_lite::pin_project! {
    /// A response body polled and dropped in its request scope.
    ///
    /// ```rust
    /// use http_body::Body;
    /// use propagation_tower::ScopedBody;
    ///
    /// fn is_empty<B: Body>(body: &ScopedBody<B>) -> bool {
    ///     body.is_end_stream()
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

impl<B: http_body::Body> http_body::Body for ScopedBody<B> {
    type Data = B::Data;
    type Error = B::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        let this = self.project();
        let _guard = this.scope.enter();
        this.inner.as_pin_mut().unwrap().poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        let _guard = self.scope.enter();
        self.inner.as_ref().unwrap().is_end_stream()
    }

    fn size_hint(&self) -> http_body::SizeHint {
        let _guard = self.scope.enter();
        self.inner.as_ref().unwrap().size_hint()
    }
}

impl<B> ScopedBody<B> {
    pub(crate) fn new(scope: &Scope, body: B) -> Self {
        Self {
            scope: scope.clone(),
            inner: Some(body),
        }
    }
}
