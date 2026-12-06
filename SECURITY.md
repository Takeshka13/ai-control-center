# Security

The current release candidate is 0.1.0. Use a private vulnerability report once a project maintainer enables a private reporting channel. Until then, contact the maintainer privately for a reporting route. Avoid including details in public issues. Share the affected version, prerequisites, impact and a minimal reproduction with synthetic files. Remove credentials, private paths and AI session contents.

AI Connect is off by default. Its experimental LAN connection uses unencrypted HTTP. Use a trusted network and confirm the pairing digits at the desktop. Revoking a device or stopping the server ends its access. [Transport and privacy](docs/AI_CONNECT.md)

TimeMachine keeps plaintext copies of in-scope content under the current user's local application data. Default exclusions are based on names and paths. Review the project scope and additional exclusions before creating a checkpoint. Restoration is journaled per file. A file changed by another program can require manual conflict resolution. [Protection scope and recovery](docs/AI_TIMEMACHINE.md)
