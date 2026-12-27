## A rework of cpal from the ground up

| Change | Rationale |
|--------|-----------|
| Rename `Device`s to `Peer`. | This is to remove the connotations that `Device` may have had that each 'object' must resolve internally to a real audio device on the backend. This is not true for many backends, and some devices my now even have multiple `Peer`s |
| Remove type erasure ... | ... |
| Split various aspects of stream manipulation into traits, e.g. `Drain`, `Pause` | ... |
