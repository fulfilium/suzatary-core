# suzatary-grant

The sign-in flows of a plugin's grant, as data and as sans-I/O machines.

## Use

- `Flow` is the closed set a manifest selects: `Password` (a word), `DeviceCode`, `AuthCode`, `JwtBearer` (tables).
  `Flow::from_toml` and `AuthCode::from_toml` read a table as a bundle spells it.
- `AuthCode` builds the consent URL (`authorize`), the token requests (`exchange`, `refresh`) and
  reads their answers (`read_exchange`, `Refreshed::read`). `State`, `Verifier` and `Challenge` bind
  a consent to the request that began it (RFC 7636); `Callback::of_query` reads what comes back.
- `DeviceCode` makes the refresh request that trades a kept refresh token for an access token.
  `Refreshed::Rotated` is an answer that also carries a new refresh token.
- `JwtBearer` makes the claims of an assertion and the token request over a signed one; the key
  signs it elsewhere.
- `Parts` names what one consent asks for and the scopes each part needs. `Parts::needs` picks the
  parts one use of a grant signs in for (`Needs`), and `AuthCode::refresh` asks for only those.
- `KeptGrant` is the one line the secret store keeps of a grant.

## Depends on

`suzatary-base`, `suzatary-health` and `suzatary-mail`.

## Develop

`cargo test -p suzatary-grant`.
