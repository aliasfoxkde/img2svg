# Security Policy

## Supported versions

The project ships continuously from `main`. Only the latest deployment at
[img2svg-aliasfoxkde.pages.dev](https://img2svg-aliasfoxkde.pages.dev/) and the
current `main` branch receive fixes; older commits are not backported.

## Reporting a vulnerability

Please report suspected vulnerabilities privately:

1. Preferred: open a private report through GitHub Security Advisories
   (**Security** tab → **Report a vulnerability**) on
   [aliasfoxkde/img2svg](https://github.com/aliasfoxkde/img2svg/security/advisories/new).
2. Fallback: email aliasfoxkde@gmail.com with the subject `img2svg security`.

Do **not** open a public issue, discussion, or pull request for a vulnerability
before it has been triaged.

## What to include

- Affected component: browser app (`crates/web`), legacy PWA (`site/`), local
  dashboard (`server.mjs`), a vendored decoder, or a dependency.
- Version or commit, browser or Node version, and operating system.
- Reproduction steps, a minimal sample file if relevant, and the impact you
  expect (for example denial of service, memory exhaustion, crafted-file crash,
  or cross-site scripting).

## Response

Reports are acknowledged on a best-effort basis, usually within a week. There is
no bug bounty. Once a fix is available it is released from `main` and credited in
the advisory unless you ask to stay anonymous.

## Scope notes

Image processing runs on untrusted input, so decoder crashes, unbounded memory
growth, and hangs on crafted files are in scope. Conversion happens on-device
and uploaded images are not sent to a server by the browser app; the local
dashboard runs on localhost.
