# Slice 1: `/healthz` running against Postgres

This file only ever holds the current slice. It gets overwritten when the slice is done.

## Goal

`cargo run -p api` starts a real server, and `GET /healthz` writes to the database and reports the result.

| Situation | Status | Body |
|---|---|---|
| Database works | 200 | `{"status":"ok","db_time":"2026-12-16T12:00:00Z"}` |
| Database can't be reached | 503 | `{"code":"db_unavailable","message":"..."}` |
| Request took too long | 503 | `{"code":"timeout","message":"..."}` |
| Anything else went wrong | 500 | `{"code":"internal","message":"..."}` |

**Why a write and not just `SELECT 1`?** Supabase pauses free projects with little database activity. A real write on every ping proves the database works and also counts as activity.

**How to use this file**
- Work from top to bottom. Don't move on until a step's **Check** passes.
- Names in `code` are the ones my tests will use, so keep them. Everything else is your choice.
- Examples use unrelated problems on purpose. Take the pattern, not the code.
- Stuck? Ask for a hint and say which step.

---

## Step 1: Clean up git

`.env` and `target/` were committed before they were ignored. Git keeps tracking a file once it's committed, even if you ignore it later.

- [ ] Add `.env` on its own line in `.gitignore` (`target` is already there).
- [ ] Stop tracking both. `--cached` removes them from git but leaves them on your disk:
  ```sh
  git rm -r --cached --quiet target .env
  ```
- [ ] If the password in `.env` has ever been a real one (not the local `portfolio` one), change it. It stays in the git history.
- [ ] Commit just this: `git add .gitignore && git commit -m "Stop tracking .env and target"`

**Check:** `git ls-files target .env` prints nothing, and both still exist on disk.

## Step 2: Get the workspace compiling

- [ ] `crates/domain/src/admin/mod.rs` is half-written, and it stops everything else from compiling. In `crates/domain/src/lib.rs`, comment out `pub mod admin;`. Don't delete the file: it's slice 2.
- [ ] In the root `Cargo.toml`, rename `[workspace.lint.rust]` to `[workspace.lints.rust]`, and `[workspace.lint.clippy]` to `[workspace.lints.clippy]`. Without the `s`, Cargo ignores both sections.
- [ ] Lints are opt-in per crate. Add this to all four crates' `Cargo.toml`:
  ```toml
  [lints]
  workspace = true
  ```

**Check:** `cargo check --workspace` succeeds. Warnings are fine for now, but "unused manifest key" must be gone.

## Step 3: Local database and first table

- [ ] In `docker-compose.yml`, change the image to `postgres:17-alpine`, because production (Supabase) runs 17. Change the volume path to `/var/lib/postgresql/data`, which is where version 17 keeps its data.
- [ ] In `.env`, rename `POSTGRES_URL` to `DATABASE_URL`. sqlx looks for that exact name when it checks your SQL at compile time, and so does `sqlx-cli`.
- [ ] Change the host in that URL from `postgres` to `localhost:5433`. The name `postgres` would only work from inside a Docker network, and 5433 is the port your compose file opens.
- [ ] Copy every key from `.env` into `.env.example`, with safe local values. This file is committed, so never put a real secret in it.
- [ ] Create a migration: `sqlx migrate add create_heartbeat`. In the new SQL file, create a table `heartbeat` that can only ever hold **one row**:
  - `id`: `smallint`, primary key, with a `CHECK` that only allows the value 1
  - `beat_at`: `timestamptz`, not null
- [ ] Start the database and apply it:
  ```sh
  docker compose up -d --wait
  sqlx migrate run
  ```

**Check:** this prints your two columns and the check constraint:
```sh
docker exec portfolio_db psql -U portfolio -c '\d heartbeat'
```

## Step 4: Domain, what a heartbeat is

The domain says **what** it needs. It knows nothing about SQL or HTTP.

**Crate:** `time` (already in the workspace). Add it to `crates/domain/Cargo.toml`.

- [ ] `crates/domain/src/error.rs`: a `RepositoryError` enum built with `thiserror`, with two variants:
  - `Unavailable`: storage can't be reached right now
  - `Unexpected`: anything else

  Each one carries the original error as a boxed `#[source]`, so you can log the cause without the domain depending on sqlx. You already have a `BoxError` alias in `crates/api/src/errors.rs` to copy the shape from.
- [ ] `crates/domain/src/system.rs`:
  - a `Heartbeat` struct with one public field, `beat_at: time::OffsetDateTime`
  - a `SystemRepository` trait with one method, `beat`, which takes `&self` and gives back a `Heartbeat` or a `RepositoryError`
- [ ] Declare both modules in `lib.rs`.

**New idea: async methods in a trait.** Axum runs handlers on several threads, so the future has to be `Send`. A plain `async fn` in a trait doesn't promise that, so spell it out in the trait:
```rust
pub trait Thermometer: Send + Sync {
    fn read(&self) -> impl Future<Output = Result<f32, SensorError>> + Send;
}

// When you implement it, a normal `async fn` is fine:
impl Thermometer for KitchenSensor {
    async fn read(&self) -> Result<f32, SensorError> { Ok(21.5) }
}
```

**Check:** `cargo check -p domain` passes, and `crates/domain/Cargo.toml` has no `sqlx` or `axum`.

## Step 5: Application, the use case

- [ ] Add `domain` to `crates/application/Cargo.toml`.
- [ ] `crates/application/src/health.rs`: a `HealthService<R>` struct that holds a repository, where `R: SystemRepository`. It needs:
  - `new(repo: R) -> Self`
  - `async fn check(&self) -> Result<Heartbeat, RepositoryError>`, which calls the repository
- [ ] Derive `Clone` on it, because Axum clones the state for every request.

It's only a thin wrapper today. What it buys you is that the rules can be tested with a fake repository and no database. That matters a lot more for admin login.

**Check:** `cargo check -p application` passes.

## Step 6: Infrastructure, the real Postgres version

- [ ] `crates/infrastructure/src/postgres/error.rs`: a function `map_sqlx(sqlx::Error) -> RepositoryError`.
  - `PoolTimedOut`, `PoolClosed`, `Io(_)` and `Tls(_)` become `Unavailable`
  - everything else becomes `Unexpected`
- [ ] `crates/infrastructure/src/postgres/system_repository.rs`: a `PgSystemRepository` struct holding a `PgPool`, with a `new(pool)`, that implements `SystemRepository`. `beat` runs **one** SQL statement that:
  - inserts row 1 with the current database time
  - updates `beat_at` if row 1 already exists
  - returns `beat_at`
- [ ] Derive `Clone` here too. Cloning a `PgPool` is cheap: it's a shared handle, not a new set of connections.
- [ ] Declare the modules in `postgres/mod.rs`.

**New idea: upsert, and SQL checked at compile time.** `query_scalar!` is for queries that return one column. It checks the SQL against your running database while compiling:
```rust
let total = sqlx::query_scalar!(
    r#"
    INSERT INTO page_views (page, total) VALUES ($1, 1)
    ON CONFLICT (page) DO UPDATE SET total = page_views.total + 1
    RETURNING total
    "#,
    page
)
.fetch_one(&self.pool)
.await
.map_err(map_sqlx)?;
```

**Check:** `cargo check -p infrastructure` passes. Then misspell a column name in the SQL and check again: it should fail to **compile**. Change it back.

## Step 7: Fix the config

The config can't load yet. I ran it: two of the defaults have the wrong type.

**Crate:** `dotenvy`, which reads `.env` into the environment. Add `dotenvy = "0.15"` to the workspace dependencies and to `crates/api`.

In `crates/api/src/config.rs`:
- [ ] The `log_format` default is the number `8081`. Make it `"text"`.
- [ ] The `request_timeout` default is a `Duration`, but `HumanDuration` reads text such as `"3s"`. Make it text like the others, and set it to `"10s"`. It must be **longer** than `postgres_acquire_timeout` (3s). Otherwise the request gives up first, and a dead database gets reported as `timeout` instead of `db_unavailable`.
- [ ] Make `port` a `u16`, here and in `HttpSettings`. Right now `PORT=99999` is accepted, and it isn't a valid port.
- [ ] Rename `postgres_url` to `database_url` to match `.env`, and use `localhost:5433` in its default too.
- [ ] Make `database_url` a `SecretString`. `AppSettings` derives `Debug`, so at the moment logging it would print your password. Turn on the `serde` feature for `secrecy` in the workspace `Cargo.toml` so it can be deserialized.
- [ ] `telementry()` and `LogFormat::parse` return `Err(())`, which tells you nothing when startup fails. Return a small `thiserror` error that includes the bad value.
- [ ] Optional: rename `telementry` to `telemetry` everywhere.

- [ ] Decide whether `LogFormat::parse` should accept `"JSON"` in capitals, and make it do that. I'll test whatever you choose.

**Check:** `cargo check -p api` passes.

## Step 8: Errors and middleware

In `crates/api/src/errors.rs`:
- [ ] Add a "database unavailable" case: status 503, code `db_unavailable`.
- [ ] Change the timeout status from 408 to 503. 408 means the **client** was too slow sending its request, but here the server was too slow.
- [ ] Implement `From<RepositoryError> for ApiError`, so `?` works in handlers. `Unavailable` becomes your new case and `Unexpected` becomes `Internal`.
- [ ] Log the cause of 500s and database 503s with `tracing::error!` before responding. The client only sees a generic message, so without this log you can't find out what broke.

In `crates/api/src/middleware.rs`:
- [ ] Keep only the timeout conversion, and make it match the status that `TimeoutLayer` produces. Remove the 400 and 422 arms: they replace the whole body, so they'd wipe out the per-field messages from your own `ApiError::Field`.
- [ ] Careful: if `TimeoutLayer` also produces 503, this middleware can't tell a timeout from your own `db_unavailable`. Work out how to keep them apart. Hint: the timeout layer can keep using a status that nothing else in your app returns.

**Check:** `cargo check -p api` passes.

## Step 9: State, handler and router

- [ ] `state.rs`: `AppState` should hold ready-to-use services, not settings. Give it a `HealthService<PgSystemRepository>` and a constructor `AppState::new(pool: PgPool) -> Self`.
- [ ] `routes/health.rs`: the handler takes `State<AppState>`, calls the service and returns the 200 body from the table at the top. Let `?` handle the errors. To write `db_time` as `2026-12-16T12:00:00Z`, put this on the field: `#[serde(with = "time::serde::rfc3339")]`.
- [ ] `lib.rs`: one public function that builds the whole app. My tests will call it:
  ```rust
  pub fn app(state: AppState, http: &HttpSettings) -> Router
  ```
  It returns `Router`, not `Router<AppState>`. `Router<AppState>` means "still **missing** its state", and it can't be served. Call `with_state` last.
- [ ] Use your existing `set_up_router`, `protect_route` and `apply` inside it, and adjust their types to fit.
- [ ] Add the middleware from step 8 with `axum::middleware::from_fn`. It has to wrap **around** the timeout layer to see its response. With `Router::layer`, the layer you add last is the outermost.
- [ ] Remove the `text/json` content-type layer. `Json` already sets `application/json`, and the layer would mislabel anything that isn't JSON.

**Check:** `cargo check --workspace` passes.

## Step 10: Document the endpoint

**Crate:** `utoipa`, which builds the OpenAPI document from your code. In the workspace dependencies:
```toml
utoipa = { version = "6.0", features = ["axum_extras", "time"] }
```

```rust
#[derive(Serialize, ToSchema)]
pub struct Kettle {
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    boiled_at: OffsetDateTime,
}

#[utoipa::path(
    get, path = "/kettle", tag = "kitchen", operation_id = "getKettle",
    summary = "Last boil", description = "When the kettle last boiled.",
    responses(
        (status = 200, description = "Known.", body = Kettle),
        (status = 503, description = "Kettle unplugged. Code: `no_power`.", body = ErrorResponse),
    )
)]
pub async fn kettle() { /* ... */ }

#[derive(OpenApi)]
#[openapi(paths(kettle))]
pub struct ApiDoc;
```

- [ ] Derive `ToSchema` on your health body, `ErrorResponse`, `ErrorCode` and `FieldError`.
- [ ] Document the handler with operation id `getHealth`, tag `system`, and all of 200, 500 and 503. The 503 description names **both** codes. Say in the description that every call writes to the database.
- [ ] `crates/api/src/openapi.rs`: a public `ApiDoc` that lists the handler.

A docs page in the browser can come later.

**Check:** `cargo check -p api` passes.

## Step 11: `main.rs`

Do these in order, and add `.context("...")` from `anyhow` to anything that can fail, so a startup error says what went wrong:

- [ ] Load `.env` with `dotenvy`. A missing file is fine, because production won't have one.
- [ ] Load the settings: defaults, then environment, then extract.
- [ ] Start logging.
- [ ] Open the pool, then run `migrate`.
- [ ] Build the app and bind a `tokio::net::TcpListener` to `0.0.0.0` and your port.
- [ ] Log the address, then serve with `axum::serve(...)`.
- [ ] Add `.with_graceful_shutdown(...)`, so running requests finish before exit. It takes a future that completes when it's time to stop. Yours must react to both Ctrl+C and SIGTERM (what Docker and Render send).
- [ ] Remove `use anyhow::Ok;`. It hides the normal `Ok`.

**New idea: wait for whichever comes first.**
```rust
tokio::select! {
    () = kettle_boiled() => println!("tea"),
    () = timer_ended() => println!("gave up"),
}
```
Look up `tokio::signal::ctrl_c` and `tokio::signal::unix::signal`.

**Check:** start it with `cargo run -p api`, then in another terminal (your `.env` sets the port to 8081):
```sh
curl -i localhost:8081/healthz           # 200, db_time changes on every call
curl -i -X POST localhost:8081/healthz   # 405, JSON body
curl -i localhost:8081/nope              # 404, JSON body
docker compose stop db
curl -i localhost:8081/healthz           # after about 3s: 503, db_unavailable
docker compose start db
curl -i localhost:8081/healthz           # 200 again, without restarting the server
```
Ctrl+C should stop the server cleanly.

## Step 12: Finish

- [ ] `cargo fmt --all`
- [ ] `cargo clippy --workspace --all-targets`. Fix what you understand and leave the rest for the review.
- [ ] `cargo sqlx prepare --workspace`. This saves the query checks in `.sqlx/`, so CI and Docker can build without a database. Commit that folder.
  - **Run it with sccache turned off:** `RUSTC_WRAPPER= cargo sqlx prepare --workspace`. Your global cargo config uses sccache, which reuses cached builds, so the query macros don't run and `.sqlx/` comes out empty.
- [ ] `git status` shows no `.env` and no `target/`. Commit **everything**, so that my changes show up separately from yours.

Then tell me **"slice 1 done"**. I'll:
1. Review your code and list what I found, marking what's worth fixing yourself.
2. Write all the tests. Unit tests: log format, config defaults, error mapping and the health service with a fake repository. Integration tests: healthy, database down, timeout, 404, 405, and responses matching the OpenAPI document.
3. Make the remaining optimizations, with what changed and why.

**Next slice:** admin login.
