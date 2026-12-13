# UwU Underground Wiki

[![Discord](https://img.shields.io/discord/452233740408717313?color=b4befe&label=discord&labelColor=1e1e2e&logo=discord&style=flat)](https://discord.gg/KTgshSbEUU)
[![License](https://img.shields.io/badge/License-BSD_3--Clause-89b4fa?labelColor=1e1e2e&logo=bsd&logoColor=white&style=flat)](https://opensource.org/license/bsd-3-clause)
[![Build](https://img.shields.io/github/actions/workflow/status/9-Developers/uwu-underground.fans/build.yml?branch=main&event=push&label=Build&labelColor=1e1e2e&style=flat&logo=githubactions&logoColor=white)](https://github.com/9-Developers/uwu-underground.fans/actions/workflows/build.yml)
[![Security](https://img.shields.io/github/actions/workflow/status/9-Developers/uwu-underground.fans/security.yml?branch=main&event=push&label=Security&labelColor=1e1e2e&style=flat&logo=trivy&logoColor=white)](https://github.com/9-Developers/uwu-underground.fans/actions/workflows/security.yml)
[![Release](https://img.shields.io/github/v/release/9-Developers/uwu-underground.fans?color=cba6f7&label=Release&labelColor=1e1e2e&style=flat&logo=github&logoColor=white)](https://github.com/9-Developers/uwu-underground.fans/releases)

A fan-run wiki for the UwU Underground community, served at
`uwu-underground.fans`. Pages are Markdown files compiled into a single Rust
executable, with article infoboxes, categories, wiki links, and search.

## Prerequisites

- Rust 1.100.1 (installed automatically from `rust-toolchain.toml` by rustup)
- Node.js and npm, for the Tailwind CSS 4.3.5 CLI used at build time

## Run locally

```sh
npm install --no-save --no-package-lock @tailwindcss/cli@4.3.5 tailwindcss@4.3.5
export PATH="$PWD/node_modules/.bin:$PATH"
cp .env.example .env
cargo run --locked
```

Open <http://127.0.0.1:8080/>. Rebuild after changing pages, templates, or
styles; content is embedded in the executable.

## Configuration

The server reads `./.env` if present; exported variables take precedence.

| Variable                      | Default       | Purpose                                     |
| ----------------------------- | ------------- | ------------------------------------------- |
| `HOST`                        | `0.0.0.0`     | Listen address (IP literal)                 |
| `PORT`                        | `8080`        | Listen port                                 |
| `RUST_LOG`                    | `info`        | Log filter                                  |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | unset         | Enables OTLP log and metric export          |
| `OTEL_EXPORTER_OTLP_HEADERS`  | unset         | OTLP authorization header                   |
| `DEPLOYMENT_ENVIRONMENT`      | `development` | Environment name reported with telemetry    |

## Writing pages

Add a Markdown file to `content/wiki/`. Its file name is the page's address:
`Fan_Art.md` is served at `/wiki/Fan_Art`. Each file starts with TOML front
matter:

```markdown
+++
title = "Fan Art"
summary = "One sentence shown in search results and category lists."
categories = ["Creative works"]

[infobox]
image = "images/fan-art.webp"
image_alt = "Describe the image"
rows = [{ label = "Started", value = "2026" }]
+++

Link to other pages with [[Main Page]] or [[Fan Art|custom text]].

## History
```

Store images in `public/images/`. The build fails on invalid front matter,
unknown images, and unsafe links. The [Wiki Guide](content/wiki/Wiki_Guide.md)
page covers the full syntax.

## Pages

| URL                          | Page                         |
| ---------------------------- | ---------------------------- |
| `/wiki/Page_Name`            | Article                      |
| `/wiki/Category:Name`        | Pages in a category          |
| `/wiki/Special:AllPages`     | Every page                   |
| `/wiki/Special:Categories`   | Every category               |
| `/wiki/Special:Search?query=`| Search                       |
| `/health`                    | Liveness probe               |

## Deployment

Railway builds the site from the GitHub repository. Merging to `main` deploys
staging at `beta.uwu-underground.fans`; moving the `production` branch to a
release tag deploys `uwu-underground.fans`. To roll back, redeploy an earlier
deployment from the Railway dashboard.

## Support

Report problems on [GitHub issues](https://github.com/9-Developers/uwu-underground.fans/issues)
or ask in the [Discord server](https://discord.gg/KTgshSbEUU).

## License

Code is available under the [BSD 3-Clause License](LICENSE).
