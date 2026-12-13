# AGENTS.md — uwu-underground.fans

## Product

A Fandom-style community wiki for UwU Underground. Pages are Markdown files in
`content/wiki/`, reviewed through git and compiled into the executable. There
are no accounts, database, or in-browser editing yet.

Track work in the **uwu-underground.fans** Linear project under
**9 Developers (9DEV)**.

## Remotes

This repository reverses the usual 9 Developers hosting rules:

- GitHub (`github.com/9-Developers/uwu-underground.fans`) is the source of
  truth. `origin` points there; push branches and `main` to GitHub only.
- Pull requests are opened, reviewed, and merged on GitHub.
- Forgejo (`git.9dev.tech/9-Developers/uwu-underground.fans`) is a pull mirror
  that syncs from GitHub every 8 hours. Never push to it; it rejects pushes and
  overwrites local changes on sync.
- Link to GitHub for source, issues, and package metadata. Forgejo links are
  only for its CI badges and Actions runs.

## Commands

| Command                                              | Purpose                          |
| ---------------------------------------------------- | -------------------------------- |
| `cargo run --locked`                                 | Build and start the local server |
| `cargo fmt --all`                                    | Format Rust                      |
| `cargo fmt --all -- --check`                         | Check formatting                 |
| `cargo clippy --all-targets --locked -- -D warnings` | Strict lint checks               |
| `cargo test --locked --all-targets`                  | Run tests                        |

`build.rs` requires `tailwindcss` on `PATH`. Install the pinned CLI into the
ignored `node_modules/` with
`npm install --no-save --no-package-lock @tailwindcss/cli@4.3.5 tailwindcss@4.3.5`
and add `node_modules/.bin` to `PATH`; the npm CLI only resolves `tailwindcss`
from the project directory. Commit `Cargo.lock` and the generated
`public/main.css`; CI fails if the CSS is stale.

To test against a local `9dev-site-lib` checkout, add a `[patch.crates-io]`
config like `fulla.fyi/dev/local-site-lib.toml` and pass it with `--config`.

## Architecture

- `src/main.rs`: `.env` loading, telemetry, and the server via `nine_dev_site_lib::server`.
- `src/wiki/`: content loading (`mod.rs`), Markdown rendering (`markdown.rs`),
  and title/slug rules (`title.rs`). All content is validated at startup and in
  tests; invalid content must fail loudly with its file path.
- `src/route/`: Axum routes. `/wiki/{title}` dispatches articles, `Category:`,
  and `Special:` pages. Non-canonical titles 308-redirect to their slug.
- `templates/`: Askama pages; `base.html` holds the header, sidebar, and footer.
- `src/style/main.css`: Tailwind source. Edit this, not `public/main.css`.
- `public/`: embedded assets. Everything under `public/images/` is fingerprinted
  automatically; register other files in `build.rs`.
- `tests/content/`: invalid content fixtures for loader tests.

## Conventions

- Titles follow MediaWiki rules: spaces become underscores, the first letter is
  capitalized, the rest is case-sensitive. Slugs are limited to ASCII
  letters, digits, and `_-().,'!`. Only `Category:` and `Special:` namespaces
  exist, and content files cannot use them.
- Markdown raw HTML is rendered as text. Links must be relative or use
  `http`, `https`, or `mailto`. Images must be files under `public/`. Keep these
  rules: content is trusted only as far as review allows.
- Keep generated listings and search in Rust; templates use Askama escaping and
  only `page.html` is marked `safe`.
- `/health` is excluded from request telemetry by `nine_dev_site_lib`.
- The manifest forbids unsafe code and denies `unwrap` and `expect`.
- Placeholder content in `content/wiki/` must not invent facts about the
  community; mark unwritten sections clearly.

## CI

CI runs in GitHub Actions on GitHub-hosted `ubuntu-24.04` runners; this
repository has no Forgejo workflows. Pin actions by commit SHA and downloaded
tools by version and SHA-256.

- `.github/workflows/build.yml`: formatting, Clippy, tests, a locked build, the
  generated CSS check, and the pinned `9dev-site-lib` OTLP smoke check.
- `.github/workflows/security.yml`: Gitleaks, Semgrep, and Trivy. Semgrep and
  Trivy reports go to GitHub code scanning.
- `.github/workflows/release.yml`: on a `vMAJOR.MINOR.PATCH` tag on `main`,
  runs build and security, then creates the GitHub release.

No deployment workflow exists; Railway deploys from GitHub (see below).

## Deployment

Railway builds and deploys from the GitHub repository,
`9-Developers/uwu-underground.fans`, with Railpack. `railpack.json` installs the
pinned Tailwind CLI that `build.rs` needs; keep it in step with the CI pin.

| Railway environment | Branch       | Domain                      |
| ------------------- | ------------ | --------------------------- |
| `staging`           | `main`       | `beta.uwu-underground.fans` |
| `production`        | `production` | `uwu-underground.fans`      |

Pull requests opened on GitHub get PR environments based on staging.

`.railway/railway.go` (the `uwu-underground.fans` partial) manages the single
app service: build command, start command `./uwu_underground_fans`, `/health`
healthcheck, restart policy, `RUST_LOG`, and `DEPLOYMENT_ENVIRONMENT`. It
preserves dashboard values for `OTEL_EXPORTER_OTLP_ENDPOINT`,
`OTEL_EXPORTER_OTLP_HEADERS`, `OTEL_EXPORTER_OTLP_PROTOCOL`, and
`OTEL_SERVICE_NAME`. It owns every service variable, so an apply deletes any
other variable set in the dashboard; declare new ones in `railway.go`, and read
the plan for deletes before applying. Non-interactive applies refuse deletes
unless given `--confirm-destructive`. The service's GitHub
source and branch are set in the dashboard. IaC does not manage domains;
register them with `railway domain <domain> --port 8080 --environment <env>`
and add the printed CNAME and TXT records to DNS. No workflow applies the
configuration; run `cd .railway && go test ./...`, then the commands below
after changing it.

```sh
railway login
railway link --project 49456b3b-4619-4992-bf80-31890579d93c --environment staging
railway status
railway config plan --environment staging
railway config apply --environment staging
```

To enable production, create an empty `production` environment, then link,
plan, and apply with `production`. Point the service at the `production`
branch and configure the domain, DNS, and production secrets.

To release, tag the commit on `main` as `vMAJOR.MINOR.PATCH` and push the tag,
which runs the release workflow. If `.railway/` changed since the last
release, plan and apply production from the tagged commit. Then move the
`production` branch to the tag:

```sh
git push origin v1.2.3
git switch --detach v1.2.3
railway link --project 49456b3b-4619-4992-bf80-31890579d93c --environment production
railway config plan --environment production
railway config apply --environment production
git switch main
git push origin v1.2.3^{commit}:refs/heads/production
```
