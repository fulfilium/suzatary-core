### Added
- **Plugin contract 0.6.** `fetch` takes a request: a target and headers. A target is a
  URL, a link credential, or a URL sent with the bearer token of a named grant. The host
  links 0.4, 0.5 and 0.6 together, and `app/wit/v0.5/plugin.wit` is 0.5 unchanged.
- A plugin's manifest declares what its requests may carry. `headers` lists the header
  names it may send, and `Authorization`, `Cookie`, `Host`, `Proxy-*` and the
  hop-by-hop headers can never be listed. A `[[plugins.reach]]` table limits an origin
  to path prefixes. A request outside them, a header or a grant the manifest does not
  declare, and a grant whose purpose or places do not cover the URL are each refused
  before anything is sent, and the refusal names the cause.
- A grant's flow is a table: `auth-code` (the authorization code with PKCE; endpoints,
  client names, consent parameters and the parts with their scopes) or `jwt-bearer`
  (a service account's key signs an assertion). The host signs in with the flow, adds
  the token as `Authorization` only to a URL the grant reaches, and withholds an answer
  that echoes the token. A `password` or `device-code` grant gives no bearer for a fetch.

### Changed
- The authorization-code flow and PKCE move from `suzatary-google` to the new unit
  `suzatary-grant`, which also holds the JWT-bearer flow and the parts of a consent. A grant
  that sends a bearer token is refused when the manifest is read if its origin is neither https
  nor loopback. Google's endpoints, parts and scopes are the data in
  `app/google/src/google/grant.toml`. The stored grant line, the secret names and the
  consent URL are the same as before.
- `PluginUrl` moves to `suzatary-health`. Percent-encoding moves from `suzatary_google::url` to `suzatary_base::form`.
