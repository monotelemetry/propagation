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
use reqwest::redirect::Policy;
use scopes::ScopedExt;

#[tokio::test]
async fn protocol_selection_controls_outgoing_headers() {
    let base = scopes::Scope::current().with(baggage::Baggage::from_iter([("file_id", "F42")]));
    let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let request = base.with(tracecontext::TraceContext::from_headers(parent, None).unwrap());
    for (cfg, b, t) in [
        (client(), true, true),
        (client().baggage(false), false, true),
        (client().trace_context(false), true, false),
        (client().baggage(false).trace_context(false), false, false),
        (
            client().trace_context(false).trace_context(true),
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

#[tokio::test]
async fn default_client_stays_on_origin_and_custom_client_keeps_redirects_disabled() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let external = format!("http://{}/private", other.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for location in [Some("/next"), None, Some(external.as_str()), Some("/next")] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = std::io::BufReader::new(&stream);
            for line in std::io::BufRead::lines(&mut reader) {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            let status = match location {
                Some(target) => format!("302 Found\r\nLocation: {target}"),
                None => "204 No Content".to_owned(),
            };
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
        }
    });
    let default = client().build().unwrap();
    let timeout = std::time::Duration::from_secs(5);
    let same = default.get(&url).timeout(timeout).send().await.unwrap();
    assert_eq!(same.status(), 204);
    assert_eq!(same.url().path(), "/next");
    let cross = default.get(&url).timeout(timeout).send().await.unwrap();
    assert_eq!(cross.status(), 302);
    other.set_nonblocking(true).unwrap();
    assert_eq!(
        other.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );

    let http = reqwest::Client::builder()
        .redirect(Policy::none())
        .build()
        .unwrap();
    let custom = reqwest_middleware::ClientBuilder::new(http)
        .with(client())
        .build();
    let response = custom.get(&url).timeout(timeout).send().await.unwrap();
    assert_eq!(response.status(), 302);
    server.join().unwrap();
}
