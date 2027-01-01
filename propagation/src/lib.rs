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

use baggage::propagation as baggage;
use scopes::Scope;
use tracecontext::propagation as trace;

/// Controls which protocols a transport accepts or forwards.
#[derive(Clone, Copy, Debug)]
pub struct Protocols {
    pub baggage: bool,
    pub trace_context: bool,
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
    /// Derives the request scope. Return all values for a field in wire order.
    pub fn receive<'a, I>(&self, base: &Scope, values: impl Fn(&'static str) -> I) -> Scope
    where
        I: IntoIterator<Item = &'a [u8]>,
    {
        let scope = if self.baggage {
            baggage::receive(base, &values)
        } else {
            base.clone()
        };
        if self.trace_context {
            trace::receive(&scope, values)
        } else {
            scope
        }
    }

    /// Returns only the header fields to replace. Preserve all other outgoing fields.
    pub fn inject<'a, 's, I>(
        &self,
        scope: &'s Scope,
        values: impl Fn(&'static str) -> I,
    ) -> Vec<(&'static str, Cow<'s, str>)>
    where
        I: IntoIterator<Item = &'a [u8]>,
    {
        let baggage = if self.baggage {
            baggage::inject(scope, &values)
        } else {
            None
        };
        let mut headers = if self.trace_context {
            trace::inject(scope, values)
        } else {
            Vec::new()
        };
        headers.extend(baggage);
        headers
    }
}
