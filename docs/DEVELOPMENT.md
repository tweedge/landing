# Developing Landing

This page covers building from source, running the test suite, and the quality gates. For the specification and user-facing behavior, see [SPEC.md](SPEC.md); for the connection-state matrix, see [CONNECTION.md](CONNECTION.md).

## Environment

- Rust 1.88+ (stable; edition 2021). Build with `cargo build`; run tests with `cargo test`.
- Rust integration tests must pass offline. They build from `config/landing.example.yml`; do not make tests depend on network access.
- Smoke tests need Chromium on `PATH` (or `CHROME_BIN`) and `websocket-client` (`python3 -m pip install websocket-client`).
- JavaScript checks use Node.js 24+ and npm (`npm ci`). There is no JS build step; the frontend is embedded with `include_str!`.
- Shell checks need `shellcheck` and `bats` (CI installs both).
- The repository follows goodbar quality gates. See [Quality gates](#6-quality-gates).

## Building from source

```sh
cargo build                             # compile the binary
cargo run -- init                       # write config/landing.yml from the embedded example
cargo run -- build                      # build dist/site and dist/landing.html
cargo run -- build --refresh-favicons
cargo run -- check-idempotent
```

Build output:

- `dist/site/` is the multi-file site served by the local server.
- `dist/landing.html` is the optional single-file export.
- `dist/config.resolved.json`, `dist/server.json`, `dist/build-info.json`, `dist/checksums.txt`.

## Install and run locally

```sh
cargo run --           # build + install + start + healthcheck
cargo run -- init      # write config/landing.yml from the embedded example
cargo run -- status
cargo run -- health
cargo run -- logs
cargo run -- restart
cargo run -- stop
cargo run -- uninstall [--purge]
```

Installed paths follow XDG conventions: site in `$XDG_DATA_HOME/landing/site`, config in `$XDG_CONFIG_HOME/landing`, and the systemd user unit in `$XDG_CONFIG_HOME/systemd/user/landing.service`. Runtime state and logs when not using systemd live in `$XDG_STATE_HOME/landing`.

Do not commit `dist/`, `target/`, `config/landing.yml`, or `assets/favicons/` (all gitignored).

## Development workflow

1. Read the relevant part of [SPEC.md](SPEC.md) before changing behavior.
2. Make the smallest change that satisfies the spec.
3. Rebuild and run the tests below.
4. If you change behavior, update [SPEC.md](SPEC.md) and [README.md](../README.md) in the same change.
5. Do not commit `dist/`, `target/`, or `assets/favicons/` (gitignored).

## Testing and validation

Run all of these before declaring work done.

### 1. Unit and build tests

```sh
cargo test
```

Covers config parsing and validation, build artifacts, idempotency, CSP headers, redirect pages, single-file output, and embedded JS consistency.

### 2. Idempotency

```sh
cargo run -- check-idempotent
```

Two builds from the same inputs must produce identical hashes.

### 3. Smoke tests (browser)

```sh
cargo run -- build
python3 tests/smoke_test.py
```

Covers group rendering, card links, the `/go/` drag payload, help UI, the minimal `/go/` page (no landing UI, status text, failure explanation and link home), and the single-file export. The harness in `tests/smoke_test.py` exposes `Browser` and `CDP` for ad hoc browser checks.

### 4. JavaScript checks

```sh
npm ci --no-audit --no-fund
npm run lint
npm run typecheck
npm test
```

Run these whenever `src/js/`, `tests/js/`, or the JS config changes. The frontend is plain classic scripts in `src/js` with no build step or modules; `core.js` stays free of DOM access. Lint catches unused code and the type check catches DOM/API drift.

### 5. Shell checks

```sh
shellcheck scripts/*.sh
for script in scripts/*.sh; do bash -n "$script"; done
bats tests/shell
```

### 6. Quality gates

The repository follows goodbar quality gates. Guidance here is not enforcement; each rule below is backed by a deterministic check.

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` - enforced by the `test` job in `.github/workflows/ci.yml`.
- `cargo test --workspace --locked` - enforced by the `test` job.
- `npm run lint`, `npm run typecheck`, and `npm test` - enforced by the `test` job.
- `shellcheck scripts/*.sh`, shell syntax checks, and `bats tests/shell` - enforced by the `install-script` job.
- `semgrep scan --config .semgrep.yml --error --metrics=off --disable-version-check --exclude target --exclude node_modules --exclude vendor .` - enforced by the `Semgrep SAST` job in `.github/workflows/security.yml`.
- `goodbar audit . --online --fail-under A` and `goodbar verify .` - enforced by `Audit the gates` in `.github/workflows/goodbar.yml`. After changing a gate, run `goodbar audit . --write` and commit `goodbar.audit.json`.

Conventions:

- Every external release archive downloaded by a script must be verified against a checksum or signature before extraction or execution.
- Workflows declare top-level read-only `permissions:`, pin every action to a full commit SHA, run on pull requests, and cancel superseded runs.
- New behavior ships with a test; bug fixes add a regression test first.
- Never weaken a workflow, test, or threshold to make a change pass - explain the need in the pull request instead.
- Commit dependency lockfiles (`Cargo.lock`, `package-lock.json`) with manifest changes.

### 7. Visual and layout verification (required for any UI change)

Do not rely on "it looks fine" or on a single screenshot. Measure, and compare regions against each other.

Capture screenshots in both themes and at multiple widths. Use the smoke harness (`tests/smoke_test.py` exposes `Browser` and `CDP`) or Chromium headless:

```python
import sys; sys.path.insert(0, "tests")
import smoke_test as st
with st.Browser("http://127.0.0.1:8080/") as b:
    b.cdp.cmd("Emulation.setDeviceMetricsOverride",
              {"width": 1920, "height": 1080, "deviceScaleFactor": 1, "mobile": False})
    b.wait_for("window.Landing", timeout=15)
    for theme in ("light", "dark"):
        b.cdp.evaluate(f"document.documentElement.dataset.theme='{theme}'", await_promise=False)
        shot = b.cdp.cmd("Page.captureScreenshot", {"format": "png"})
        open(f"/tmp/landing-{theme}.png", "wb").write(base64.b64decode(shot["result"]["data"]))
```

Test at least 390px (mobile), 780px, and 1920px, in light and dark.

Check for color bands and seams. A common failure is a strip at the top (or any edge) that differs from the page background because a transparent canvas, margin collapse, or an overlay shows through. Sample pixels and compare, do not eyeball:

```python
from PIL import Image
im = Image.open("/tmp/landing-dark.png").convert("RGB")
w, h = im.size
top = im.getpixel((w // 2, 2))
mid = im.getpixel((w // 2, h // 2))
assert top == mid, f"top {top} != mid {mid}"
prev = None
for y in range(60):
    px = im.getpixel((w // 2, y))
    if prev and sum(abs(px[i] - prev[i]) for i in range(3)) > 4:
        print("edge at y=", y, prev, "->", px)
    prev = px
```

Check alignment numerically. Compare bounding boxes, not impressions. For a centered element, its center must equal the viewport center; for a left-aligned element, its left edge must equal the container's left edge. For a row, the vertical centers of the icon, input, and button must match:

```python
b.cdp.evaluate("""(function(){
  function r(sel){var e=document.querySelector(sel);var b=e.getBoundingClientRect();
    return {l:b.left,r:b.right,t:b.top,b:b.bottom,cx:(b.left+b.right)/2,cy:(b.top+b.bottom)/2};}
  return JSON.stringify({form:r('.hero-search'),input:r('#landing-search'),
    icon:r('.hero-search .search-icon'),go:r('.hero-search-go')});
})()""", await_promise=False)
```

Check the DOM for leftovers. After removing a component, confirm no markup, CSS, or JS remains:

```bash
grep -rn "site-header\|site-footer\|bookmarks\|header-bg\|brand" src/ scripts/ config/
grep -o "site-header\|site-footer\|bookmarks" dist/site/styles.css dist/site/app.js dist/site/index.html
```

Check computed styles, not just pixels. Verify the actual background, overlay, and variables:

```python
b.cdp.evaluate("JSON.stringify({html:getComputedStyle(document.documentElement).backgroundColor,"
                "body:getComputedStyle(document.body).backgroundColor,"
                "after:getComputedStyle(document.body,'::after').backgroundColor})", await_promise=False)
```

Functional checks:

- `http://localhost:8080/` renders and links resolve for the current network.
- `http://localhost:8080/go/ha/` shows only the minimal "Opening …" page, then redirects.
- An unavailable target (e.g. `/go/router/?mode=wan`) explains why and links to `/`.
- No CSP errors in the browser console.
- The configured theme (`theme.mode`, default `dark`) applies; reduced-motion still works.
- Search is focused on load, suggestions appear, and Enter searches the provider.
- Floating controls do not overlap content at any tested width.

When a user reports a visual issue, reproduce it at their viewport and theme first. Do not dismiss it because a default-size screenshot looks fine. Compare the exact region they mention against a reference region and report the measured values.

### 8. Debugging a persistent visual bug efficiently

A recurring top-band bug took several rounds because each fix addressed a plausible cause without first proving which layer produced the wrong pixels. Follow this order so a bug like that is solved in one or two passes.

1. Get the user's artifact, and measure it. Ask for a screenshot if one is not provided. Sample the exact problem region and a known-good region, in the user's theme. Compare numeric RGB values, do not eyeball.
2. Identify which layer owns the wrong color. A color that is neutral gray or the browser's default is the canvas (`html`/viewport), not our `body`/`--bg`. Our warm palette colors are ours; a neutral color is the UA. This one distinction (canvas vs. our layer) usually names the bug.
3. Measure geometry, not just color. Print the bounding rects of `html`, `body`, the first child, and `document.scrollingElement`. If `body.top > 0`, a margin collapsed through it and the strip above is the canvas. Check `getComputedStyle` for `margin`, `padding`, `background`, and `zi`-index.
4. Reproduce in a harness at the user's viewport and device pixel ratio, not a default 780px window. Use `Emulation.setDeviceMetricsOverride` with their width/height and `deviceScaleFactor`.
5. Rule out stale delivery before changing code. Confirm what is actually served with `curl`, what is installed on disk, and what the service worker cached. Compare hashes. "I cleared cache" does not clear CacheStorage, and an extension can inject its own styles/scripts. If the served bytes are already correct, the bug is in the browser's environment, not the build.
6. Prefer a fix that does not depend on the failing layer. For a canvas that may not paint the way we expect, put the solid background on a fixed, viewport-covering layer (`body::before`) rather than relying on `html`. Test the fix with that layer forced off to prove independence.
7. Fix the root cause too. After the robust workaround, also remove the trigger (for example, replace a collapsing `margin-top` with `padding-top`), then re-measure at every tested width and theme.
8. Re-read the user's reports literally. Their words ("top 5% is a different color", "neutral gray") contain the diagnosis. Match their observation to a layer; do not substitute a nearby plausible theory.

Common trap: sampling only the interior (`mid` pixel) and declaring success. A band at the edge only shows when you compare the first few rows against the middle and against a margin column (`x = 3px`), not just the center line.

Reproduce in the user's actual browser, not just Chromium. When a user says "it still happens in <browser>", run that browser headless against the served page and screenshot it:

```bash
librewolf --headless --no-remote --profile /tmp/lw --screenshot /tmp/lw.png \
  --window-size=1920,1080 http://127.0.0.1:8080/
```

Then measure the screenshot. A fresh profile rules out cache and service workers. This is how the GitHub icon bug was found: the tile was correct, but `loading="lazy"` on the `<img>` left the icon blank in LibreWolf. Do not assume a Chromium-only result generalizes.

### 9. Verifying native browser behavior (drag, clipboard, bookmarks)

Synthetic `DragEvent`s are not proof. `new DragEvent(...)` with a fresh `DataTransfer` skips the browser's own drag machinery, so it cannot reveal which flavor a real drop consumes. The `/go/` bookmark bug is the cautionary case: a Chromium `DataTransfer` check passed while LibreWolf still bookmarked the direct service URL, because Gecko injects its own flavor that the synthetic test never creates.

Facts worth remembering about Gecko drag data:

- For an `<a>`, Firefox fills `text/x-moz-url` (`"<url>\n<title>"`), `text/x-moz-url-data`, `text/x-moz-url-desc`, `text/uri-list`, and `text/plain` before dispatching `dragstart` (`EventStateManager::DetermineDragTargetAndDefaultData` -> `nsContentAreaDragDrop::AddStringsToDataTransfer`). A `dragstart` handler can still overwrite them: `eDragStart` is `Mode::ReadWrite`, and `text/x-moz-url*` is exempt from the internal-flavor write block in `DataTransfer.cpp`.
- Firefox Places chooses the drop flavor by fixed priority: `text/x-moz-url`, tab, `text/plain` (`PlacesUIUtils::URI_FLAVORS`). `text/uri-list` is not in that list. So a handler that sets only `text/uri-list`/`text/plain` loses to the pre-filled `text/x-moz-url`. Overwrite `text/x-moz-url*` too if Firefox/LibreWolf must honor your payload.

Prove it with a real pointer drag and then read the result from disk:

```bash
Xvfb :99 -screen 0 1920x1080x24 &
cat > /tmp/lwtest/user.js <<'EOF'
user_pref("marionette.port", 2829);
user_pref("dom.security.https_only_mode", false);
user_pref("dom.security.https_only_mode.upgrade_local", false);
EOF

DISPLAY=:99 librewolf --no-remote --profile /tmp/lwtest --marionette \
  --new-instance "http://127.0.0.1:8080/" &
```

Get the source and target coordinates from the page, not by guessing. Marionette reports CSS pixels relative to the viewport; `xdotool` uses root/screen pixels:

```python
from marionette_driver.marionette import Marionette
m = Marionette(host="127.0.0.1", port=2829); m.start_session()
print(m.execute_script("""
  var b=document.querySelectorAll('.card')[0].getBoundingClientRect();
  return JSON.stringify({cx:b.left+b.width/2, cy:b.top+b.height/2,
    ix:window.mozInnerScreenX, iy:window.mozInnerScreenY});
"""))
```

Convert with `screen = viewport + mozInnerScreenX/Y`. Confirm the offset first by hovering and checking `document.querySelectorAll('.card:hover').length`; a wrong offset makes the drag grab empty space and silently do nothing.

Perform the drag with the real pointer, slowing down and pausing over the toolbar so Firefox registers a drop target:

```bash
DISPLAY=:99 xdotool mousemove $SRC_X $SRC_Y; sleep 0.4
DISPLAY=:99 xdotool mousedown 1; sleep 0.5
for x in ...; do DISPLAY=:99 xdotool mousemove $x 220; sleep 0.15; done
DISPLAY=:99 xdotool mousemove $TARGET_X $TARGET_Y; sleep 1.2
DISPLAY=:99 xdotool mouseup 1; sleep 2
```

Read the outcome from the profile, not from the UI. `places.sqlite` is locked while LibreWolf runs, so copy `places.sqlite` and `places.sqlite-wal` before querying (a WAL-only write is invisible if you copy the main file alone):

```bash
cp /tmp/lwtest/places.sqlite* /tmp/db/
sqlite3 /tmp/db/places.sqlite \
  "select b.title,p.url from moz_bookmarks b
   left join moz_places p on p.id=b.fk where b.type=1 order by b.id desc limit 5;"
```

Always run the control: temporarily remove the fix, rebuild, and repeat the drag on a fresh profile. If the control stores the wrong value and the fixed build stores the right one, you have proven causation rather than correlation.

## Definition of done

- `cargo test` passes.
- `cargo run -- check-idempotent` passes.
- `npm run lint`, `npm run typecheck`, and `npm test` pass.
- `shellcheck scripts/*.sh`, shell syntax checks, and `bats tests/shell` pass.
- `semgrep scan --config .semgrep.yml --error ... .` reports 0 findings.
- `goodbar audit . --online --fail-under A` and `goodbar verify .` pass.
- `python3 tests/smoke_test.py` passes (when Chromium is available).
- For UI changes: screenshots captured at 390/780/1920px in light and dark, with top/edge pixels compared to the page background and alignment measured numerically.
- `landing restart` succeeds and `landing health` returns OK.
- [SPEC.md](SPEC.md) and [README.md](../README.md) reflect any behavior change.
- No stale references to removed features (extensions, userscripts, CDN, `?go=`).
