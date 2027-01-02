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

use std::convert::Infallible;

use baggage::Baggage;
use http::Request;
use http::Response;
use http_body_util::BodyExt;
use http_body_util::Empty;
use propagation_tower::server_layer;
use scopes::Scope;
use tower::Layer;
use tower::ServiceExt;
use tower::service_fn;
use tracecontext::TraceContext;

const P: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

fn req() -> Request<()> {
    Request::builder()
        .header("traceparent", P)
        .header("baggage", "file_id=F42")
        .body(())
        .unwrap()
}

fn fields() -> (bool, bool) {
    let scope = Scope::current();
    let baggage = Baggage::from_scope(&scope);
    let trace = TraceContext::from_scope(&scope);
    (
        baggage.is_some_and(|bag| bag.get("file_id") == Some("F42")),
        trace.is_some_and(|t| t.traceparent() == P),
    )
}

#[tokio::test(flavor = "current_thread")]
async fn only_enabled_protocols_are_bound_while_polling() {
    for (protocol, expected) in [
        (server_layer(), (true, true)),
        (server_layer().baggage(false), (false, true)),
        (server_layer().trace_context(false), (true, false)),
        (
            server_layer().baggage(false).trace_context(false),
            (false, false),
        ),
        (server_layer().baggage(false).baggage(true), (true, true)),
    ] {
        let s = protocol.layer(service_fn(|_: Request<()>| async move {
            tokio::task::yield_now().await;
            assert_eq!(fields(), expected);
            Ok::<_, Infallible>(Response::new(Empty::<&'static [u8]>::new()))
        }));
        let resp = s.oneshot(req()).await.unwrap();
        resp.into_body().collect().await.unwrap();
        assert_eq!(fields(), (false, false));
    }
}
