### Changed

- Settings no longer waits for the box when an untrusted device asks to be trusted. It draws "Trusting this device…" (or, for the card, "Waiting for a trusted device to tap the card in the Inbox.") at once and stays so until the chain it pulls says the key is trusted, whatever became of the answer. A wrong code is still refused in the box's words ("4 tries left"), and an ask that got no answer offers "Ask again" with the same code or key. The toast "This device is trusted." is gone.
