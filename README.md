# landing

[![License](https://img.shields.io/github/license/tweedge/landing)](https://github.com/tweedge/landing)
[![CI](https://github.com/tweedge/landing/actions/workflows/ci.yml/badge.svg)](https://github.com/tweedge/landing/actions/workflows/ci.yml)
[![Written By](https://img.shields.io/badge/written%20by-some%20nerd-red.svg)](https://chris.partridge.tech)
[![Follow author on Bluesky](https://img.shields.io/bluesky/followers/tweedge.net)](https://bsky.app/profile/tweedge.net)
[![Follow author on Mastodon](https://img.shields.io/mastodon/follow/108210086817505115?domain=https%3A%2F%2Fcybersecurity.theater)](https://cybersecurity.theater/@tweedge)

A local-first start page for your homelab. A single Rust binary builds, installs, and serves itself on `localhost`.

Landing lists grouped links, detects Internet and home-LAN reachability in the browser, and picks the right URL for each service: LAN URLs at home, public URLs away, and LAN URLs when home offline. `/go/<service>/` redirects make bookmarks network-aware, and each service's real favicon can be fetched at build time.

There is no cloud build, no CDN, no browser extension, and no userscript. The build and install happen on your machine. The server embeds the frontend (templates, CSS, JS) and the example config, so a release binary is self-contained.

![Landing at home, at home offline, and away](docs/home-away-offline.gif)

Drag any service card to your browser's URL bar or bookmarks bar. The drag carries `/go/<service>/`, not the host it resolves to, so the same bookmark opens the LAN URL at home and the public URL when away. At home Plex opens `https://plex.lan:32400/`, and away it opens `https://app.plex.tv/`.

![Dragging a service card to the URL bar and opening the LAN URL at home and the public URL away](docs/drag-to-urlbar.gif)

<details><summary>Light theme</summary>

![Landing, light theme](docs/screenshot-light.png)

</details>

## Quick start

Install the prebuilt binary on Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/tweedge/landing/main/scripts/install.sh | sh
```

The installer picks the right binary for your architecture (amd64, arm64, arm, 386), verifies it against the release's published checksum (`SHA256SUMS`, or GitHub's recorded digest for older releases), and installs to `/usr/local/bin` (or `~/.local/bin` when that is not writable). Pin a version with `VERSION=v1.0.0`, or choose a directory with `INSTALL_DIR=~/bin`.

Then write a starter config, edit it, and start:

```sh
landing init
$EDITOR config/landing.yml
landing
```

`landing` builds the site, installs it under XDG paths, installs and starts a systemd user service when available, and runs a healthcheck. Open <http://localhost:8080/>. `config/landing.yml` is gitignored, so your real hosts and URLs never get committed. The tracked [`config/landing.example.yml`](config/landing.example.yml) is the template.

## Commands

- `landing` (or `landing install`): build, install, start, and healthcheck.
- `landing init`: write a starter `config/landing.yml` from the embedded example (`--force` overwrites).
- `landing build`: build `dist/` from `config/landing.yml`.
- `landing start`, `landing stop`, `landing restart`: manage the installed service.
- `landing status`, `landing health`, `landing logs`: check the service, request the health path, and show recent logs.
- `landing uninstall`: stop and remove installed files; keeps your config unless `--purge`.
- `landing build --refresh-favicons`: re-fetch all autoloaded favicons.

## Install layout

Paths respect `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, and `XDG_STATE_HOME`.

- `~/.local/share/landing/`: installed site in `site/`, plus `server.json`, `config.resolved.json`, and `build-info.json`.
- `~/.local/state/landing/`: PID file and log when running as a detached process without systemd.
- `~/.config/landing/landing.yml`: installed copy of your configuration.
- `~/.config/systemd/user/landing.service`: systemd user unit.

## Configuration

Run `landing init` to create `config/landing.yml`, then edit it. The full schema, defaults, and validation rules live in [`docs/SPEC.md`](docs/SPEC.md). Most setups only touch a few fields:

```yaml
site:
  title: Landing
  subtitle: Homelab

theme:
  mode: dark            # dark (default) or light (auto is not supported)
  accent: "#f0a06a"

server:
  host: 127.0.0.1
  port: 8080

groups:
  - id: home
    name: Home
    icon: home
    links:
      - id: ha
        name: Home Assistant
        icon: auto
        url: https://ha.example.com/
        lan_url: http://ha.lan/
```

- A link needs at least one of `url` and `lan_url`. `lan_url` is preferred at home and `url` away.
- `availability: lan_only` or `wan_only` restricts a link to that state.
- `probe: false` excludes a link from LAN probing; `probe_url` points the probe at a lightweight path.
- `hotkey` adds a digit shortcut. `hidden: true` keeps a link out of the UI while still allowing its `/go/<slug>/` redirect.
- `theme` also controls `accent`, colors, radius, density, font, card style, and the optional background image, overlay, blur, brightness, position, and size.
- `search` controls the web search box: `engine` must contain `{query}`, and `engine_name` labels it. `suggest_url` is proxied through the local server for suggestions; set it to `""` to disable them. `search.open_in_new_tab` chooses whether searches open in a new tab.
- `groups` are orderable with `order`; links can also set `order`, `target`, and `icon_background`.

### Favicons

By default each link has `icon: auto`, which asks the build to fetch the service's real favicon and cache it in `assets/favicons/` (gitignored). An explicit `icon` (a built-in name such as `play` or `server`, a local file path, or a remote URL when `build.allow_remote_assets: true`) always wins; the example config uses explicit icons so it builds fully offline.

- Discovery parses `<link rel="icon">`, `shortcut icon`, `apple-touch-icon`, and `mask-icon`, then falls back to `/favicon.ico`.
- The build tries `favicon_url`, then `url`, then `lan_url`, and accepts self-signed certificates (the hostname must still match). `favicons.allow_private_hosts` must be `true` for LAN addresses.
- If a configured URL only answers on the other scheme (`http` vs `https`), the build still fetches the icon and warns with the corrected URL.
- `landing build --refresh-favicons` re-fetches all autoloaded icons; `favicon_refresh: true` on a link re-fetches just that one.
- Autoloaded favicons are fetched at build time; the served page makes no third-party icon requests unless you explicitly configure a remote `icon` or background URL with `build.allow_remote_assets: true`.
- Groups always use explicit icons. `defaults.icon` (default `link`) is the fallback when a link has no icon; it never falls back to a letter badge.

Global favicon settings:

```yaml
favicons:
  enabled: true
  timeout_ms: 5000
  max_bytes: 1048576
  allow_private_hosts: false
  cache_dir: assets/favicons
```

## How network detection works

- Two independent checks: Internet access probes public URLs (`https://example.org/` with `example.com` and `gstatic.com/generate_204` fallbacks), and home LAN checks probe your configured `lan_url`s. Both are shown as separate pills.
- States are `lan`, `lan-offline` (home without Internet), `wan`, and `offline`. The pill menus let you force Auto, Home, Away, Online, or Offline, and there is a **Recheck now** action.
- Rechecks are event-driven (load, `online`/`offline`, focus, tab visibility, before a redirect, manual). There is no background timer.
- The local server runs both probes itself: `/api/location` probes configured LAN URLs, `/api/connectivity` probes the Internet URLs, and `/api/network` returns both. This bypasses browser HTTPS-only upgrades that break `http://*.lan/` probes. The homepage can fall back to browser probes when `server.probe: false`, but `/go/` redirect pages only call the server endpoints and will report unavailable; leave `server.probe: true` if you use bookmark redirects.
- Captive portals are detected from standard connectivity-check endpoints and are never treated as home. Configure endpoints under `probe.captive_portal`.
- `probe.lan.accept_untrusted_cert` (default `true`) accepts self-signed LAN certificates for LAN probes only; public Internet, captive-portal, and suggestion checks always verify TLS, and hostname and handshake signatures are still checked. `probe.lan.pin_certificates` plus `probe.lan.pins` can pin SHA-256 fingerprints. `probe_expect` on a link requires a known substring in the probe response.
- The example config sets `probe.homepage: true`, which rewrites card links and probes on the homepage. Set it to `false` to keep the homepage quiet and resolve each link only when its `/go/<slug>/` page opens.
- See [`docs/CONNECTION.md`](docs/CONNECTION.md) for the full per-service state matrix.

## Bookmarks and help

- Clicking a service card opens the service; dragging it carries `/go/<service>/`, which resolves the current network state. Browsers do not let a page create bookmarks automatically, so drag the card or right-click it and choose **Bookmark Link**.
- The floating control cluster also has a help button (or press `?`) with network-state explanations, keyboard shortcuts, and hidden features.
- Hidden features include `/go/ha/`, `?mode=lan|wan|offline`, `?delay=0..5000`, `?now=1`, and `?help=1`.
- Redirects are immediate by default (`redirect.delay_ms: 0`). `/go/` pages are standalone and never load the landing UI; on failure they explain why and offer **Try again** and **Go to Landing**.
- Set `site.favicon` to a built-in icon name or a local asset path if you want a custom page icon.

## Security and privacy

- The server binds to `127.0.0.1` by default. Changing `server.host` exposes the page to the network; the entrypoint warns.
- No analytics, trackers, cookies, third-party fonts, or third-party icons at runtime.
- Probes are `GET`, credential-free, `no-store`, and side-effect-free; they target only configured URLs.
- Redirects are allowlist-only; `/go/<slug>/` never accepts arbitrary URLs.
- Favicon fetching is build-time only, bounded, credential-free, and opt-in for private hosts.
- `noindex` is enabled by default.

## More docs

- [Specification](docs/SPEC.md): requirements, architecture, configuration schema, runtime behavior, security, and acceptance criteria.
- [Connection handling](docs/CONNECTION.md): per-service state matrix for Home/Away and Online/Offline.
- [Development](docs/DEVELOPMENT.md): building from source, running locally, testing, quality gates, and UI verification.
- [Example config](config/landing.example.yml): tracked template and test fixture.

## License

MIT - see [LICENSE](LICENSE).
