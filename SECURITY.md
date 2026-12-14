# Security policy

Lumora runs with administrator rights and installs the PawnIO driver, so security reports are taken seriously.

## Reporting a vulnerability

Please **do not open a public issue** for security problems. Use GitHub's private
**“Report a vulnerability”** button on the repository's *Security* tab instead.
Include the version, steps to reproduce and what an attacker could achieve.

## What Lumora exposes

| Surface | Bound to | Protection |
|---|---|---|
| Notification listener `:47820` | `127.0.0.1` only | requires the `X-Lumora` header, a local `Host` and no `Origin` (web pages cannot reach it) |
| Phone remote `:47830` | home network, **off by default** | Private network profile only, firewall rule limited to the local subnet, private-IP clients only, per-PC secret key (QR) stored in an HttpOnly cookie, wrong-key rate limit, lighting-only API |
| Updates | GitHub releases | signed with the project's updater key; unsigned updates are rejected |

Settings files are sanitised on load and import, and every value shown in the UI is escaped.
The app sends no telemetry.
