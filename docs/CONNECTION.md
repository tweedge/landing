# Connection handling

Landing reports two independent facts: location (are we on the home LAN? Home or Away) and connectivity (is the Internet reachable? Online or Offline). They are checked independently and shown as two pills, so one never waits on the other. Location is decided by probing the configured LAN URLs; connectivity is decided by probing the public Internet URLs. A captive portal forces Away.

Each service is then resolved from its own probe result plus these two facts:

- `healthy`: its preferred URL is reachable.
- `degraded`: its preferred URL is not reachable, but a fallback URL is, and we are not offline.
- `unreachable`: no URL for it is reachable.

The preferred URL is the LAN URL when Home and the public URL when Away. A service with only a LAN URL has no fallback; a service with only a public URL has no LAN preference.

## State matrix

### Home + Online

- LAN + public: LAN reachable -> healthy, LAN URL.
- LAN + public: LAN down, public reachable -> degraded, public URL.
- LAN + public: both down -> unreachable, no link.
- LAN only: reachable -> healthy, LAN URL.
- LAN only: down -> unreachable, no link.
- Public only: reachable -> healthy, public URL.
- Public only: down -> unreachable, no link.

### Home + Offline

- LAN + public: LAN reachable -> healthy, LAN URL.
- LAN + public: LAN down -> unreachable, no link (public is unreachable offline).
- LAN only: reachable -> healthy, LAN URL.
- LAN only: down -> unreachable, no link.
- Public only: unreachable, no link.

Offline does not rule out the home LAN. If LAN resources are reachable and healthy while offline, they stay usable.

### Away + Online

- LAN + public: public reachable -> healthy, public URL.
- LAN + public: public down -> unreachable, no link (LAN is not reachable away).
- LAN only: unreachable, no link.
- Public only: reachable -> healthy, public URL.
- Public only: down -> unreachable, no link.

### Away + Offline

- Any service: unreachable, no link.

## Redirects (`/go/<slug>/`)

A redirect checks only its own target, not every service, for speed. It resolves the target with the same matrix using the current location and connectivity, then navigates. If the target is unreachable, it explains why and links home.

## Pills

- Home/Away comes from the LAN probe. It reports Home when the majority of LAN checks pass (and no captive portal is detected). Each service still keeps its own result, so a single down host is reported as unreachable or degraded rather than flipping the pill.
- Online/Offline comes from the Internet probe, independent of the LAN probe.

Both pills are informational; the per-service state is what drives links.
