### Fixed
- **A plugin account's calendar provider no longer depends on its bundle being named for the
  provider.** Each provider lists the directory names of the bundles that serve it: a table of
  `graph-calendar` or `microsoftmail` reads as Microsoft, and one of `google-calendar` or `gmail`
  as Google. Before, only a bundle named `microsoft` or `google`, which no bundle is, had a provider.
