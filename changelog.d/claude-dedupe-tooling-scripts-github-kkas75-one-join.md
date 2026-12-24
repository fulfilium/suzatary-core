### Fixed

- `scripts/roadmap-push.sh` makes one commit when it joins origin's commits, with the pictures
  drawn from the joined store. Git could merge the two pictures as text and commit them, and the
  public scan then refused the push.
