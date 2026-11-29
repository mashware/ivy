---
id: asp_decoded-transports-bypass-wire-header-parsing_e2gkev
slug: decoded-transports-bypass-wire-header-parsing
name: Decoded fake transports cannot prove wire header conversion
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T23:05:09.017Z'
updated_at: '2026-11-28T23:05:09.017Z'
last_verified: '2026-11-28T23:05:09.017Z'
file_paths:
- crates/app/src/usage/oauth/http.rs
- crates/app/src/usage/oauth/tests.rs
- crates/app/src/usage/oauth/feed.rs
symbols:
- Https
- the_real_transport_preserves_long_and_date_form_retry_after_headers
- retry_after_is_not_shortened_or_overflowed_by_fast_open_refresh
content_hashes:
  crates/app/src/usage/oauth/http.rs: sha256:863581d50db1ba8e292c00e903675efeae5fc7156911958550f7e2d89af88923
  crates/app/src/usage/oauth/tests.rs: sha256:569ce55e9e30b7868c2e1a482d074795a12f193d4715c5161daffe65eea1b536
  crates/app/src/usage/oauth/feed.rs: sha256:7aaeaad23036ec523af527a3a706e81c94a211b3a7185fa67750a3d5d52663b3
tags:
- http
- retry-after
- test-disguise
feature_id: feat_term-core_nx0g1r
---

## What it does

A fake transport returning Retry-After as Option<u64> bypasses the production conversion
of the HTTP header. Numeric fixtures can remain green while HTTP-date values are ignored
or long provider waits are shortened. Exercise the actual wire-to-header conversion and
the resulting scheduling deadline independently. Both delay-seconds and HTTP-date are
protocol inputs; a short delay alone cannot bind the full provider hold.

## Where it lives

crates/app/src/usage/oauth/http.rs (Https); crates/app/src/usage/oauth/tests.rs
(the_real_transport_preserves_long_and_date_form_retry_after_headers);
crates/app/src/usage/oauth/feed.rs
(retry_after_is_not_shortened_or_overflowed_by_fast_open_refresh). #300 used loopback
production HTTP conversion and compiling wire-parser/scheduling mutations; no
live-provider compatibility is inferred.
