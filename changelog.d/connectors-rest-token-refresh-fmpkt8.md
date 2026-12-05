### Changed
- **A plugin's mail grant signs in with a token it mints, and keeps a rotated refresh token.** The
  IMAP and SMTP doors take a password or a bearer, and the host reads a grant's stored value into
  one in one place: a `device-code` grant now signs in to its mail server with an access token
  minted from its refresh token, not with the stored value itself. When a token endpoint returns
  a new refresh token, the host writes it back under that grant's own name, for `device-code` and
  `auth-code` grants alike; a sign-in that fails writes nothing.
