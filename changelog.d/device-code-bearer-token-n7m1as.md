### Changed
- **A `device-code` grant gives a bearer token for a `fetch`.** A bundle declares the flow as a
  table (`kind = "device-code"`, `token`, `client-id`, `scope`), and the host trades the grant's
  stored refresh token for an access token at that endpoint. A token endpoint that is not https or
  loopback is refused when the manifest is read. The bare word `device-code` is no longer a flow.
