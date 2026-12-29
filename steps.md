---
project: portfolio-api
repo: /home/dositadi/projects/rust/portfolio-api
slice: "1b"
tags: [project, steps]
created: 2026-12-24
updated: 2026-12-24
status: not started
---

# Slice 1b Steps: Foundations every endpoint needs

Back to [[Steps Index]] · Before: [[Slice 1 Steps]] · Next: [[Slice 2 Steps]] or [[Slice 3 Steps]]

**Goal:** the frontend can read the API docs, and **every** failure comes back in one JSON shape.

| Situation                    | Status | Code                                  |
| ---------------------------- | ------ | ------------------------------------- |
| Broken JSON, bad query value | 400    | `bad_request`                         |
| Body too large               | 413    | `payload_too_large`                   |
| Wrong content type           | 415    | `unsupported_media_type`              |
| Valid JSON, invalid values   | 422    | `unprocessable_entity` + `fields`     |
| Too many requests            | 429    | `rate_limited` + `Retry-After` header |
| Handler panicked             | 500    | `internal`                            |

**Stuck?** `porfolio-api-ref/crates/api/src/middleware.rs` solves steps 1b.4 and 1b.5. Try first, then compare.

## Step 1b.1: Dependencies
- [ ] OK the new crates: `utoipa-scalar` 0.4 (docs page) and `tower_governor` 0.8 (rate limiting)
- [ ] Add both to the workspace and to `crates/api`. `utoipa-scalar` needs its `axum` feature.
- [ ] Add the `catch-panic` feature to `tower-http`.

**Check:** `cargo check -p api`

## Step 1b.2: Serve the spec and the docs page
**File:** `crates/api/src/routes/mod.rs`

- [ ] `GET /openapi.json` returns `ApiDoc::openapi()` as JSON
- [ ] `GET /docs` shows Scalar: merge `Scalar::with_url("/docs", spec)` into the router (import `utoipa_scalar::Servable`)
- [ ] Add them in `app`, **not** in `routes()`. A test checks that `routes()` and the spec list the same paths, and these two aren't in the spec.

**Check:** `localhost:8081/docs` lists `getHealth` in a browser.

## Step 1b.3: JSON errors for bad requests
**Files:** new `crates/api/src/extract.rs`, plus `errors.rs`

Axum's own `Json`, `Query` and `Path` answer bad input in plain text. Wrap them:
```rust
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(KitchenError))]
pub struct Recipe<T>(pub T);

impl From<JsonRejection> for KitchenError { /* look at rejection.status() */ }
```

- [ ] `AppJson<T>`, with `FromRequest`
- [ ] `AppQuery<T>` and `AppPath<T>`, with `FromRequestParts` (they don't read the body)
- [ ] New `ApiError` variants and `ErrorCode`s: `PayloadTooLarge`, `UnsupportedMediaType`, `RateLimited`
- [ ] Convert each rejection by its `status()`. Send your own short message; the rejection's text describes your internals.
- [ ] A bad `Path` value becomes 404: a malformed id is simply something that doesn't exist.

**Rule from now on:** handlers take `AppJson`, never `axum::Json`. Responses still use `Json`. Request types get `#[serde(deny_unknown_fields)]`, so a typo from the frontend fails loudly.

**Check:** `cargo check -p api`. No endpoint takes a body yet, so I'll test this with a throwaway route.

## Step 1b.4: Body limit and rate limit
**Files:** `config.rs`, `middleware.rs`, `main.rs`, `.env.example`

Body limit:
- [ ] Add `DefaultBodyLimit::max(...)` in `app`, 1 MiB, from a setting `BODY_LIMIT_BYTES`.
- [ ] Why this and not tower-http's `RequestBodyLimitLayer`: one route can raise this limit, which slice 6 needs for images.

Rate limit:
- [ ] Settings: burst (default 10), refill period (default 1s), and `CLIENT_IP_SOURCE`, an enum: `peer`, `x_forwarded_for`, `cf_connecting_ip`
- [ ] Implement tower_governor's `KeyExtractor` to read the IP from that source
- [ ] For `x_forwarded_for`, use the **last** entry. The client can write anything in the earlier ones; the last was added by your proxy.
- [ ] Turn its error into your JSON 429 with a `Retry-After` header in seconds, at least 1
- [ ] It keeps one entry per IP in memory: call `retain_recent()` every minute in a background task
- [ ] In `main.rs`, serve with `into_make_service_with_connect_info::<SocketAddr>()`, or `peer` finds no IP
- [ ] Put it **inside** the logging and request-id layers, so rejected requests are still logged. The layer added last runs first.

**Check:** the first 10 or so return 200, then 429:
```sh
for i in $(seq 15); do curl -s -o /dev/null -w '%{http_code}\n' localhost:8081/healthz; done
curl -i localhost:8081/healthz   # has retry-after while limited
```

## Step 1b.5: Panics and request ids
- [ ] `CatchPanicLayer::custom(...)`: log the panic, answer with `ApiError::Internal`
- [ ] In your `request_id` middleware, also put the id on the **response** as `X-Request-Id`. The user can quote it, and you can find the log line.
- [ ] Always make your own id; ignore one sent by the client.

**Check:** add a temporary route that calls `panic!`, confirm the JSON 500 and that the server keeps running, then remove it. `curl -i` shows `x-request-id`, and the same id is in the log.

## Step 1b.6: Document it
- [ ] Every operation can now return 429, plus 500 and 503 `timeout`. Add 429 to `getHealth`.
- [ ] These repeat on every endpoint: read about utoipa's `IntoResponses` and see if one shared type can carry them.
- [ ] Update `.env.example` with the new settings.

**Check:** `/docs` shows the new statuses.

## Step 1b.7: Finish
- [ ] `cargo fmt --all`, `cargo clippy --workspace --all-targets`, commit
- [ ] Tell me **"slice 1b done"**. I review and write tests for every row of the table above.