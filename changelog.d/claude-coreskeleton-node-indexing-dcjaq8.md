### Changed

- A warm load of the conversations does less work after the lines' restore: the lines' index holds each node once, it scans the held lines for retired keys only when an own line asks, and the own lines' settle reads its two device rows together.
