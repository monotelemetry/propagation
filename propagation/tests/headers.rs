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

use baggage::Baggage;
use propagation::Protocols;
use scopes::Key;
use scopes::Scope;
use tracecontext::TraceContext;

const PARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-03";

#[test]
fn local_baggage_wins_on_receive_and_existing_members_win_on_inject() {
    let protocols = Protocols::default();
    let outer = Scope::new().with(Baggage::from_header("tenant=local;tag").unwrap());
    let _outer = outer.enter();
    let received = protocols.receive(&outer, |key| {
        (key == "baggage").then_some(b"tenant=remote,file=42;flag".as_slice())
    });
    assert_eq!(Baggage::from_scope(&outer).unwrap().get("file"), None);
    {
        let _inner = received.enter();
        assert_eq!(
            Baggage::current().unwrap().to_header().unwrap(),
            "tenant=local;tag,file=42;flag"
        );
        let headers = protocols.inject(&received, |key| {
            (key == "baggage").then_some(b"tenant=existing".as_slice())
        });
        assert_eq!(headers.len(), 1);
        let (key, value) = &headers[0];
        assert_eq!(*key, "baggage");
        assert_eq!(value, "tenant=existing,file=42;flag");
        assert!(
            protocols
                .inject(&received, |name| (name == *key).then_some(value.as_bytes()))
                .is_empty()
        );
    }
    assert_eq!(Baggage::current().unwrap().get("file"), None);
}

#[test]
fn receiving_no_valid_members_preserves_the_baggage_binding() {
    let protocols = Protocols::default().trace_context(false);
    let unbound = Scope::new();
    let empty = unbound.with(Baggage::new());
    for header in [None, Some(""), Some("invalid")] {
        let values = |_| header.map(str::as_bytes);
        let request = protocols.receive(&unbound, values);
        assert_eq!(Baggage::from_scope(&request), None);
        let request = protocols.receive(&empty, values);
        assert_eq!(Baggage::from_scope(&request), Some(&Baggage::new()));
    }
}

#[test]
fn valid_members_fill_an_explicitly_empty_binding() {
    let base = Scope::new().with(Baggage::new());
    let incoming = b"file=42;tag";
    let request = Protocols::default().receive(&base, |name| {
        (name == "baggage").then_some(incoming.as_slice())
    });
    let bag = Baggage::from_scope(&request).unwrap();
    assert_eq!(bag.to_header().unwrap().as_bytes(), incoming);
    assert_eq!(Baggage::from_scope(&base), Some(&Baggage::new()));
}

#[test]
fn repeated_baggage_headers_combine_once_without_a_local_binding() {
    let protocols = Protocols::default().trace_context(false);
    let scope = Scope::new();
    let headers = protocols.inject(&scope, |_| [b"a=1".as_slice(), b"b=2;flag"]);
    let header = &headers[0].1;
    assert_eq!(header, "a=1,b=2;flag");
    assert!(protocols.inject(&scope, |_| [header.as_bytes()]).is_empty());
}

#[test]
fn trace_headers_are_forwarded_as_a_pair() {
    let protocols = Protocols::default().baggage(false);
    let scope = protocols.receive(&Scope::new(), |name| match name {
        "traceparent" => Some(PARENT.as_bytes()),
        "tracestate" => Some(b"edge=one".as_slice()),
        _ => unreachable!(),
    });
    let trace = TraceContext::from_scope(&scope).unwrap();
    assert_eq!(trace.trace_id(), &PARENT[3..35]);
    assert_eq!(trace.flags(), 3);
    let headers = protocols.inject(&scope, |_| None);
    assert_eq!(
        headers,
        [
            ("traceparent", PARENT.into()),
            ("tracestate", "edge=one".into())
        ]
    );
    for key in ["traceparent", "tracestate"] {
        assert!(
            protocols
                .inject(&scope, |name| (name == key)
                    .then_some(b"existing".as_slice()))
                .is_empty()
        );
    }
}

#[test]
fn invalid_or_missing_parents_clear_only_the_request_trace() {
    static REQUEST: Key<u32> = Key::new();
    let trace = TraceContext::from_headers(PARENT, Some("edge=one")).unwrap();
    let outer = Scope::new().with(REQUEST.value(42)).with(trace.clone());
    let _outer = outer.enter();
    for parent in [None, Some("invalid")] {
        let protocols = Protocols::default();
        let request = protocols.receive(&outer, |key| match key {
            "traceparent" => parent.map(str::as_bytes),
            "baggage" => Some(b"file=42".as_slice()),
            _ => None,
        });
        let _request = request.enter();
        assert_eq!(TraceContext::current(), None);
        assert_eq!(REQUEST.get(), Some(42));
        assert_eq!(
            protocols.inject(&request, |_| None),
            [("baggage", "file=42".into())]
        );
    }
    assert_eq!(TraceContext::current(), Some(trace));
}

#[test]
fn disabled_protocols_skip_the_carrier_and_preserve_bindings() {
    let trace = TraceContext::from_headers(PARENT, None).unwrap();
    let base = Scope::new()
        .with(trace.clone())
        .with(Baggage::from_iter([("team", "local")]));
    let protocols = Protocols::default().baggage(false).trace_context(false);
    let skip = |_: &'static str| -> Option<&'static [u8]> { unreachable!() };
    let scope = protocols.receive(&base, skip);
    assert_eq!(TraceContext::from_scope(&scope), Some(&trace));
    assert_eq!(
        Baggage::from_scope(&scope).unwrap().get("team"),
        Some("local")
    );
    assert!(protocols.inject(&scope, skip).is_empty());
}
