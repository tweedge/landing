const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");

const coreSource = fs.readFileSync(
  path.join(__dirname, "..", "..", "src", "js", "core.js"),
  "utf8"
);

function loadCore() {
  const window = { location: { href: "https://landing.example/" } };
  vm.runInNewContext(coreSource, { URL, URLSearchParams, Uint8Array, window });
  return window.LandingCore;
}

const Core = loadCore();

test("normalizeSlug accepts trimmed lowercase slugs and rejects unsafe ones", () => {
  assert.equal(Core.normalizeSlug("  Home-Assistant  "), "home-assistant");
  assert.equal(Core.normalizeSlug("bad/slug"), "");
  assert.equal(Core.normalizeSlug(""), "");
});

test("classify combines LAN and Internet reachability", () => {
  assert.equal(Core.classify({ location: "home", connectivity: "online" }), "checking");
  assert.equal(Core.classify({ lan: true, internet: true }), "lan");
  assert.equal(Core.classify({ lan: false, internet: true }), "wan");
  assert.equal(Core.classify({ lan: true, internet: false }), "lan-offline");
  assert.equal(Core.classify({ lan: false, internet: false }), "offline");
  assert.equal(Core.classify({}), "checking");
});

test("resolveLink prefers LAN at home and public away", () => {
  const link = {
    url: "https://public.example/",
    lan_url: "http://lan.example/",
    availability: "always",
  };
  assert.equal(
    Core.resolveLink(link, { location: "home", connectivity: "online", lanOk: true }).href,
    "http://lan.example/"
  );
  assert.equal(
    Core.resolveLink(link, { location: "away", connectivity: "online", lanOk: null }).href,
    "https://public.example/"
  );
  const offline = Core.resolveLink(link, { location: "away", connectivity: "offline" });
  assert.equal(offline.available, false);
});

test("parseRedirect honors overrides and clamps delay", () => {
  const config = {
    redirect: {
      enabled: true,
      delay_ms: 1500,
      max_delay_ms: 5000,
      allow_mode_override: true,
      allow_delay_override: true,
    },
  };
  const parsed = Core.parseRedirect("/go/ha/", "?mode=wan&delay=9000", "/", config, "");
  assert.equal(parsed.slug, "ha");
  assert.equal(parsed.mode, "wan");
  assert.equal(parsed.delay, 5000);
  assert.equal(Core.parseRedirect("/go/-bad/", "", "/", config, "").error, "invalid");
});

test("findLink matches by normalized slug", () => {
  const config = { groups: [{ links: [{ slug: "ha", name: "Home Assistant" }] }] };
  assert.equal(Core.findLink(config, "HA").name, "Home Assistant");
  assert.equal(Core.findLink(config, "missing"), null);
});
