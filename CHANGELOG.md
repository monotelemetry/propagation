# Changelog

## propagation-v0.1.0 (2027-01-02)

- Use `Protocols::receive` and `Protocols::inject` to carry W3C Baggage and Trace Context over a custom transport. Both protocols default to enabled and can be switched independently.

## propagation-tower-v0.1.0 (2027-01-02)

- Add Tower server and client layers for HTTP and gRPC. Scope request processing and streamed bodies, and preserve existing outgoing headers.

## propagation-actix-v0.1.0 (2027-01-02)

- Receive Baggage and Trace Context in Actix Web handlers and streamed responses. Enable the `awc` feature to forward headers on client requests.

## propagation-poem-v0.1.0 (2027-01-02)

- Bind incoming Baggage and Trace Context while a Poem endpoint handles a request and produces its response body.

## propagation-reqwest-v0.1.0 (2027-01-02)

- Forward the active Baggage and Trace Context on Reqwest requests. The default redirect policy follows same-origin redirects and stops at a change of origin.
