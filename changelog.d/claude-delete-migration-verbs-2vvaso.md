### Removed
- The three one-shot migration verbs `suzatary device migrate-push`, `suzatary mail move-grants` and `suzatary migrate-ignores`, and the code only they ran. The deploy's `migrate-ignores --check` step goes too, and the old token directory path with the verb that read it. The data push still refuses a store whose `.gitignore` lacks `/.writes`, and now says the line to add.
