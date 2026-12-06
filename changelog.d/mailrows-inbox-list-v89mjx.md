### Changed
- **The mail list reads the same rows as before; the plan's mail line is closed by a measurement.** A list of 50 over 3,000 generated messages takes 58 ms, and notmuch's two calls are 59 ms of it, so the 50 file reads are under the noise. No memo or header-only path was added. `measure_one_list_over_a_generated_maildir` in `io-mail` (run by hand with `--ignored`) prints the figures.
