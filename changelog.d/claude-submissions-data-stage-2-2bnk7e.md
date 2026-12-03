### Added

- A submission is declared data: a `Submission::Smtp` holds an endpoint, how its connection is
  secured (`STARTTLS` or TLS from the first byte, the certificate pinned or not) and the grant
  admitted to send there. A grant that is not for sending, or does not reach that server, never
  becomes one.

### Changed

- Microsoft and the local Proton Bridge send through one SMTP conversation. The grant's flow picks
  the AUTH mechanism: `PLAIN` for a password, `XOAUTH2` for a device-code token. `SMTPUTF8` and
  `BODY=8BITMIME` go on `MAIL FROM` only when the message needs them and the server offers them.
  Microsoft's connection is now made by this code too, with a one-minute connect timeout, `EHLO
  localhost`, and the Bridge's reply handling; the Bridge's timeout rises from 30 seconds to one
  minute. An endpoint declared public refuses an address on this box, and the Bridge's declared
  loopback refuses any other.
- IMAP and SMTP share the endpoint's dial and TLS handshake. A connection to an IMAP server now
  gives up on an address after one minute instead of the system's connect timeout.

### Removed

- The `lettre` SMTP transport and its `rustls-tls` and `hostname` features; the crate stays for
  addresses and envelopes.
