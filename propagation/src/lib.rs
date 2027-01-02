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

#![forbid(unsafe_code)]
//! W3C propagation for transport adapters. Both protocols are enabled by default.

use std::borrow::Cow;

use baggage::BAGGAGE;
use baggage::Baggage;
use scopes::Scope;
use tracecontext::TRACEPARENT;
use tracecontext::TRACESTATE;
use tracecontext::TraceContext;

/// Combines Baggage and Trace Context for a custom transport. Both are enabled by default.
/// Disabling a protocol leaves its scope binding and outgoing headers untouched.
#[derive(Clone, Copy, Debug)]
pub struct Protocols {
    baggage: bool,
    trace_context: bool,
}

impl Default for Protocols {
    fn default() -> Self {
        Self {
            baggage: true,
            trace_context: true,
        }
    }
}

impl Protocols {
    /// Enables or disables W3C Baggage. Enabled by default.
    pub fn baggage(mut self, enabled: bool) -> Self {
        self.baggage = enabled;
        self
    }

    /// Enables or disables W3C Trace Context. Enabled by default.
    pub fn trace_context(mut self, enabled: bool) -> Self {
        self.trace_context = enabled;
        self
    }

    /// Derives the request scope. Match header names case-insensitively
    /// and return all values for each field in wire order.
    /// Incoming Baggage fills missing keys. With no valid members, an unbound
    /// scope stays unbound and an explicitly empty binding stays empty.
    /// A valid version 00 `traceparent` replaces the inherited trace. A missing,
    /// repeated or invalid parent clears it, including any inherited `tracestate`.
    pub fn receive<'a, I>(&self, base: &Scope, values: impl Fn(&'static str) -> I) -> Scope
    where
        I: IntoIterator<Item = &'a [u8]>,
    {
        let mut scope = base.clone();
        if self.baggage
            && let Ok(mut incoming) = Baggage::extract(values(BAGGAGE))
            && !incoming.is_empty()
        {
            if let Some(local) = Baggage::from_scope(base)
                && !local.is_empty()
            {
                incoming.retain(|k, _| local.get(k).is_none());
                if !incoming.is_empty() {
                    let mut merged = local.clone();
                    merged.extend_from(&incoming);
                    scope = scope.with(merged);
                }
            } else {
                scope = scope.with(incoming);
            }
        }
        if self.trace_context {
            scope = match TraceContext::extract(values(TRACEPARENT), values(TRACESTATE)) {
                Some(trace) => scope.with(trace),
                None => scope.with(TraceContext::UNSET),
            };
        }
        scope
    }

    /// Returns only the outgoing headers that need to change.
    ///
    /// Match header names case-insensitively and return all values in wire order.
    /// For each returned header, replace every existing value with the single
    /// returned value. Preserve all other headers.
    /// Existing Baggage members take precedence. If either trace header is present,
    /// the result omits both `traceparent` and `tracestate`.
    pub fn inject<'a, 's, I>(
        &self,
        scope: &'s Scope,
        values: impl Fn(&'static str) -> I,
    ) -> Vec<(&'static str, Cow<'s, str>)>
    where
        I: IntoIterator<Item = &'a [u8]>,
    {
        let mut headers = Vec::new();
        if self.trace_context
            && let Some(trace) = TraceContext::from_scope(scope)
            && values(TRACEPARENT).into_iter().next().is_none()
            && values(TRACESTATE).into_iter().next().is_none()
        {
            headers.push((TRACEPARENT, Cow::Borrowed(trace.traceparent())));
            if let Some(state) = trace.tracestate() {
                headers.push((TRACESTATE, Cow::Borrowed(state)));
            }
        }
        if self.baggage
            && let Some(value) = Baggage::from_scope(scope)
                .unwrap_or(&Baggage::new())
                .merge_headers(values(BAGGAGE))
        {
            headers.push((BAGGAGE, Cow::Owned(value)));
        }
        headers
    }
}
