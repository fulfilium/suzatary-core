### Changed
- The Settings page reads its overview again when a sync the box ran moves the health of its sources or models, without a tap. The box announces it on `GET /api/overview/events`, one digest frame, and the page asks again only when the digest differs from the last it heard.
