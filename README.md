# portfolio-api (reference)

Rust backend for the portfolio site. DDD as a Cargo workspace:

| Crate                   | Layer                                             | Depends on               |
| ----------------------- | ------------------------------------------------- | ------------------------ |
| `crates/domain`         | business types, rules, repository traits          | nothing project-specific |
| `crates/application`    | use cases                                         | `domain`                 |
| `crates/infrastructure` | Postgres (sqlx), later Supabase Storage and email | `domain`                 |
| `crates/api`            | Axum HTTP, OpenAPI (utoipa), config, `main`       | all of the above         |

## Run locally

```sh
cp .env.example .env              # local settings (DATABASE_URL etc.)
docker compose up -d --wait       # Postgres 17 on localhost:5433
sqlx migrate run                  # apply migrations (needs sqlx-cli)
cargo run -p api                  # http://localhost:8080
```

- Health: `GET /healthz`
- API docs: <http://localhost:8080/docs> (spec at `/openapi.json`)

### Reload on save

```sh
cargo install --locked bacon      # once
just dev                          # starts the DB, then `bacon server`
```

[bacon](https://dystroy.org/bacon/) rebuilds and restarts the API whenever a file in `crates/` or
`migrations/` changes (job config in `bacon.toml`). Use this for development; the Docker image is
for checking and shipping the production build.

## Check

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets
cargo test --workspace            # needs the database running (sqlx::test makes a fresh DB per test)
cargo sqlx prepare --workspace    # after changing any SQL in query!/query_scalar!; commit .sqlx/
```

CI (`.github/workflows/ci.yml`) runs all of these on every push to `main` and every pull request,
plus `cargo sqlx prepare --workspace --check` and a Docker build.

## Docker

```sh
docker build -t portfolio-api .
# Inside a container, `localhost` is the container itself: reach the compose DB via the host.
docker run --rm -p 8080:8080 --add-host=host.docker.internal:host-gateway \
  -e DATABASE_URL=postgres://portfolio:portfolio@host.docker.internal:5433/portfolio \
  portfolio-api
```

The image builds without a database (`SQLX_OFFLINE=true` uses `.sqlx/`), runs as a non-root user
on distroless, logs JSON, and listens on `PORT` if set (Render), otherwise 8080.
