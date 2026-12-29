# Security policy

## Supported versions

Fixes go into the latest release only. Update before you report a problem.

## Report a vulnerability

Do not open a public issue. Use GitHub's private form instead:
[Report a vulnerability](https://github.com/jyjeanne/crustly/security/advisories/new).

Please include:

- the version (`crustly --version`) and the operating system;
- what an attacker can do, and what they need for it;
- the steps to reproduce it, with a small example if you can.

Remove API keys and private code from what you send.

Crustly is maintained in spare time: there is no guaranteed delay for an
answer or a fix. The advisory is published with the release that has the fix,
and names you if you wish.

## What counts

Crustly runs commands and edits files at the request of a model, so its
protections are what matters most. For example:

- an action that should ask for approval and does not;
- a read or a write outside the allowed paths, or in one of `deny_paths`;
- a cloned repository that runs a program or changes your settings without
  your consent;
- an API key that is logged, stored in clear text by Crustly, or sent to the
  wrong server;
- a request that reaches a private address through `web_fetch` or
  `http_request`.

A model that writes wrong code, or an action you approved, is not a
vulnerability. The [security model](docs/guides/SECURITY_MODEL.md) describes
what Crustly protects and what it does not.

## Check a download

Each release from v0.6.1 has a `SHA256SUMS` file, and a record of the workflow
that built it:

```bash
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify crustly-linux-amd64.tar.gz --repo jyjeanne/crustly
```
