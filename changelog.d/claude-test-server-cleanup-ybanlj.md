### Fixed

- A test's server runs on a runtime its test holds, so the listener and the conversation workers stop and a running round finishes before the test's directory goes, and nothing writes into it afterwards.
