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

use std::io::Read;
use std::io::Write;

use propagation_reqwest::client;
#[tokio::test]
async fn protocol_selection_controls_outgoing_headers() {
    let base = scopes::Scope::current().with(baggage::Baggage::from([("file_id", "F42")]));
    let request = tracecontext::propagation::receive(&base, |k| {
        (k == "traceparent")
            .then_some(b"00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01".as_slice())
    });
    use scopes::ScopedExt;
    for (cfg, b, t) in [
        (client(reqwest::Client::builder().no_proxy()), true, true),
        (
            client(reqwest::Client::builder().no_proxy()).baggage(false),
            false,
            true,
        ),
        (
            client(reqwest::Client::builder().no_proxy()).trace_context(false),
            true,
            false,
        ),
        (
            client(reqwest::Client::builder().no_proxy())
                .baggage(false)
                .trace_context(false),
            false,
            false,
        ),
        (
            client(reqwest::Client::builder().no_proxy())
                .trace_context(false)
                .trace_context(true),
            true,
            true,
        ),
    ] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let reader = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut bytes = [0; 4096];
            let mut n = 0;
            while !bytes[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                let r = s.read(&mut bytes[n..]).unwrap();
                assert!(r > 0);
                n += r;
            }
            s.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .unwrap();
            String::from_utf8_lossy(&bytes[..n]).to_lowercase()
        });
        let http = cfg.build().unwrap();
        http.get(format!("http://{addr}/"))
            .send()
            .in_scope(request.clone())
            .await
            .unwrap();
        let out = reader.join().unwrap();
        assert_eq!(out.contains("baggage: file_id=f42"), b);
        assert_eq!(out.contains("traceparent:"), t);
    }
}
