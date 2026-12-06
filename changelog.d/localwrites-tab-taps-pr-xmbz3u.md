### Changed
- **A tap is the tab's own object.** Tapping a card to perform it, dismissing it or dropping its
  coding session is now a signed object the tab keeps and sends as it sends a line, so a tap
  made with no signal waits on the device and goes when the signal returns. The card says
  "Tapped 14:02 · not at the box yet", then "at the box", and says "sent" only when the box
  records it; a tap the box refuses stays on the card in the box's words until you tap again.
  The routes for these taps are gone, and a page of an older build is told to reload. A card
  that may have gone has no "I checked" button for now.
