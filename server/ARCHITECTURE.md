# Server architecture

The backend owns authenticated account services, synchronization, persistence, and realtime delivery. It must never receive local encryption keys or raw desktop secrets.

Each user is the sole owner of their personal workspace. Organization membership
is separate from mailbox, notification, report and cursor ownership. Organization
roles are looked up in PostgreSQL for each request. The role is not a JWT claim.
See [workspaces and domain transition](../infrastructure/WORKSPACES.md).
