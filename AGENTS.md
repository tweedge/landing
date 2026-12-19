# Agent instructions

Guidance for agents and contributors working on Landing. Read this before changing code. Full build, test, and verification steps live in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## What this project is

Landing is a local-first homelab start page implemented as a single Rust binary. A user installs it (prebuilt release or `cargo build`), runs `landing init` to write `config/landing.yml`, edits it, and runs `landing` to build, install, and serve it on `localhost`. There is no cloud build, CDN, extension, or userscript.

Authoritative behavior lives in [docs/SPEC.md](docs/SPEC.md). If code and spec disagree, treat the spec as intent and either fix the code or update the spec deliberately; do not leave them inconsistent. The per-service connection-state matrix lives in [docs/CONNECTION.md](docs/CONNECTION.md).

## Repository map

- `src/main.rs`: CLI entrypoint (clap): `build`, `install`, `start`, `stop`, `restart`, `status`, `health`, `logs`, `uninstall`, `init`, `check-idempotent`, `serve`.
- `src/lib.rs`: library root; embeds the example config as `TEMPLATE_CONFIG`.
- `src/config.rs`: typed config model, normalization, and validation.
- `src/build.rs`: build engine; site, single-file export, redirect pages, manifest, service worker, CSP headers, checksums, and idempotency.
- `src/serve.rs`: local static server (tiny_http); loopback binding, security headers, `/healthz`, `/api/location`, `/api/connectivity`, `/api/network`, `/api/suggest`.
- `src/lifecycle.rs`: XDG paths, install, systemd unit, foreground fallback, healthcheck, status, logs, uninstall, `init`.
- `src/favicon.rs`: build-time favicon fetch, HTML icon discovery, image normalization, cache.
- `src/tls.rs`: shared HTTP client construction, rustls provider, and the opt-in self-signed verifier used for LAN probes and favicon fetching.
- `src/theme.rs`, `src/csp.rs`, `src/pwa.rs`, `src/templates.rs`, `src/icons.rs`: theme CSS, CSP construction, generated PWA icons, minijinja rendering, built-in SVG icons.
- `src/js/core.js`: pure helpers (slug, state classification, link resolution, redirect parsing); no DOM access.
- `src/js/site.js`: page runtime (probes, search, dialogs, redirect controller).
- `src/js/redirect.js`: minimal `/go/<slug>/` runtime; must not depend on `site.js`.
- `src/js/icons.js`, `src/js/sw.js`: client icons and service worker template.
- `src/styles/main.css`: all styles, including the redirect page.
- `src/templates/`: `index.html.j2`, `redirect.html.j2`, `404.html.j2`.
- `config/landing.example.yml`: tracked example/template config (also embedded in the binary).
- `config/landing.yml`: personal config (gitignored; write it with `landing init`).
- `tests/build_tests.rs`: Rust integration tests.
- `tests/smoke_test.py`: Chromium smoke tests and CDP harness.
- `tests/js/core.test.js`: Node unit tests for `core.js`.
- `tests/shell/install.bats`: Bats tests for the release installer.
- `scripts/install.sh`: checksum-verified release installer.
- `scripts/build-release.sh`: cross-builds Linux release archives and `SHA256SUMS`.
- `docs/`: [SPEC.md](docs/SPEC.md), [CONNECTION.md](docs/CONNECTION.md), [DEVELOPMENT.md](docs/DEVELOPMENT.md), and README images.
- `package.json`, `package-lock.json`, `eslint.config.mjs`, `tsconfig*.json`: JS lint, type-check, and test tooling.
- `.github/`, `.semgrep.yml`, `goodbar.toml`, `goodbar.audit.json`: CI, security gates, and quality-gate records.
- `assets/favicons/`: build-time favicon cache (gitignored; never commit).

## Environment and workflow

- Rust stable (edition 2021). JavaScript checks use Node.js 24+ and npm. Smoke tests need Chromium and `websocket-client`. Shell checks need `shellcheck` and `bats`.
- Read the relevant part of [docs/SPEC.md](docs/SPEC.md) before changing behavior.
- Make the smallest change that satisfies the spec, rebuild, and run the checks in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
- If you change behavior, update [docs/SPEC.md](docs/SPEC.md) and [README.md](README.md) in the same change.
- Do not commit `dist/`, `target/`, `config/landing.yml`, or `assets/favicons/` (all gitignored).

## Invariants to preserve

- **No landing UI on `/go/` pages.** `redirect.html.j2` + `redirect.js` only. Never load `site.js` there.
- **CSP hashes must match inline content.** If you change inline CSS/JS/JSON, the build must recompute hashes. The server skips the `_headers` CSP for `/go/` paths so the page's meta CSP applies; keep that behavior.
- **Redirect pages use `full_css`** (theme variables + main CSS), not raw `main.css`, or colors break.
- **No periodic background probes.** Rechecks are event-driven only (load, online/offline, focus, visibility, redirect, manual).
- **No homepage probing by default.** `probe.homepage` defaults to `false`, so cards link to `/go/<slug>/` and resolve on demand. The example config sets it to `true` to probe and rewrite links on the homepage.
- **Card drag payload is the `/go/` URL.** Cards navigate directly to the service on click, but `dragstart` sets `text/x-moz-url`, `text/x-moz-url-data`, `text/x-moz-url-desc`, `text/uri-list`, and `text/plain` to `/go/<slug>/` so a card dropped on the bookmarks bar is a network-aware link. `text/x-moz-url` is mandatory because Gecko pre-fills it from the anchor's raw `href` before `dragstart`, and Firefox Places prefers it over `text/uri-list` and `text/plain`.
- **Server-side probe is preferred.** The homepage calls `/api/location` (LAN) and `/api/connectivity` (Internet) first; browser probes are the fallback. `/go/` redirect pages call only the server endpoints and have no browser fallback, so `server.probe: false` breaks redirects. This bypasses browser HTTPS upgrades such as LibreWolf's `dom.security.https_only_mode.upgrade_local`.
- **Provider suggestions go through the server.** The browser calls `/api/suggest`; it never contacts the provider directly. Set `search.suggest_url` to `""` to disable suggestions. Search targets the web only; it does not search or filter local services.
- **Redirects are allowlist-only.** `/go/<slug>/` resolves only configured links; never accept arbitrary URLs.
- **Favicons are build-time only.** The served page makes no third-party icon requests. Explicit `icon` values win; only `icon: auto` triggers a fetch. The cache in `assets/favicons/` is local and gitignored; never commit it.
- **Loopback by default.** `server.host` defaults to `127.0.0.1`; warn if changed.
- **Deterministic output.** No timestamps or nondeterministic ordering in built files.

## Code conventions

- Rust: keep the binary self-contained and platform-light (glibc targets); use `anyhow` for errors.
- JavaScript: classic scripts in `src/js` with no build step and no modules; ES2022 syntax is supported by the type-check config. Keep `core.js` free of DOM access.
- CSS: single `src/styles/main.css`; use existing theme variables (`var(--bg)`, `var(--accent)`, etc.).
- Templates: Jinja2/minijinja; escape user/config content; keep the redirect template minimal.
- Do not add comments unless they explain non-obvious intent.

## Common pitfalls

- **CSP blocks inline content** after editing templates or JS: rebuild so hashes update; check the browser console.
- **Stale service worker** serves old HTML/CSS: the SW is network-first for assets and versioned by build hash, but clearing browser cache often does not clear CacheStorage. Unregister it or clear site data when testing.
- **Favicon cache hides changes**: use `--refresh-favicons` or delete the specific file in `assets/favicons/`.
- **Browser HTTPS-Only upgrades make LAN probes fail**: the server-side `/api/location` and `/api/connectivity` probes are the fix; do not fix it by rewriting URLs.
- **`/go/ha` vs `/go/ha/`**: both resolve; keep relative asset paths working for both.
- **Top/edge color band**: a transparent `html` canvas or a collapsed margin can show the browser default color above `body`. Keep the solid `--bg` on the fixed `body::before` layer and avoid a collapsing `margin-top` on the first child (`body.top` must be 0). Verify by sampling the first rows and a margin column.
- **Overlay tint**: the background overlay must only apply when a background image is set, or it muddies the base color in both themes.

## Definition of done

- All checks listed in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) pass, including `cargo test`, `cargo run -- check-idempotent`, JS checks, shell checks, Semgrep, and goodbar when available.
- For UI changes: screenshots at 390/780/1920px in light and dark, with edge pixels compared to the background and alignment measured numerically.
- `landing restart` succeeds and `landing health` returns OK.
- [docs/SPEC.md](docs/SPEC.md) and [README.md](README.md) reflect any behavior change.
- No stale references to removed features (extensions, userscripts, CDN, `?go=`).
