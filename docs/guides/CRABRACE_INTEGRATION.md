# Crabrace

Crustly no longer has a Crabrace client. Earlier versions carried a
`CrabraceIntegration` wrapper around the `crabrace` crate and a provider
auto-update loop, but nothing in Crustly ever called them: providers have
always come from the config (`[providers]`, see `config.toml.example`), never
from a Crabrace registry. Both, and the `crabrace` dependency, were removed.

## The `[crabrace]` config section

The section is still read, so existing configs keep loading:

```toml
[crabrace]
enabled = true
base_url = "http://localhost:8080"
auto_update = true
update_interval_seconds = 3600
```

None of these settings has an effect. The one check left is that
`base_url` is not empty while `enabled` is `true`; set `enabled = false`
or delete the section to skip it. The environment variables
`CRUSTLY_CRABRACE_ENABLED`, `CRUSTLY_CRABRACE_URL` and
`CRUSTLY_CRABRACE_AUTO_UPDATE` still set these keys, with no effect either.
