### Fixed
- A tap made while the inbox's newest objects were still being fetched, such as the link a calendar's Allow sends on after the grant is performed, was refused with "this store waits for 2 objects not on this device yet" and never tried again. The tap now waits for those objects inside the store's own turn and then writes.
### Changed
- A calendar link whose host does not resolve is no longer cut short after five seconds in the plugin's HTTP agent: that bound was added on a wrong guess and the check it was meant for never ran in the failing case.
