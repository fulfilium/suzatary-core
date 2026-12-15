### Fixed
- The secretary's page no longer shows a model reply written as call markup (`<invoke>`, `<parameter name="…">`) as the answer. The box reads such a reply as unreadable and asks the model again; if the second reply is markup too, the round ends on the usual "could not be read" line.

### Changed
- The secretary's system text lists each verb as the item of `calls` that runs it (`verb`, `description`, `args`), no longer in the shape of a native tool definition, and says that the model has no tools.
