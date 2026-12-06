### Changed
- **A bundle declares how its account submits mail.** A manifest may hold `[submission]`, either
  `kind = "smtp"` with `endpoint`, `security` and `grant`, or `kind = "raw-post"` with `url`,
  `field`, `encoding = "base64url"` and `grant`. The grant must be declared in the same manifest,
  be for sending, and reach the endpoint or the url; a manifest that breaks one is refused with
  words that name the key. The core's Gmail send is now such a submission, sent by one function
  for both Gmail accounts, with the same sorting of a send that did not go from one that may have.
