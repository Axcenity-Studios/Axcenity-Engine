# Dedicated server samples

Samples for running `axcenity-server` as a service (engineering audit EA07-12). They are starting points to copy, not something Axcenity publishes. How the server behaves is in `docs/architecture/networking.md`.

| File | What it is |
|---|---|
| `axcenity-server.service` | A systemd unit: runs as its own user, keeps its certificate and saves in `/var/lib/axcenity-server`, logs JSON to the journal, answers `GET /health` on 127.0.0.1:8080, and stops cleanly on `systemctl stop`. |
| `Dockerfile` | A container around a server you built (`cargo build --release -p axcenity-server`), with the game mounted at `/game`, a `/data` volume, Docker's `HEALTHCHECK` on `/health`, and JSON logs. `docker stop` stops it cleanly. |

Both pass `--log-format json` and `--health`. Both are checked by the server's test `the_service_samples_use_only_flags_the_server_takes`, which fails if a flag they pass is renamed. The Dockerfile's image was run once by hand on 2026-12-01 (with the package install left out, which the cloud can't reach): `/health` answered, the logs were JSON, and `docker stop` stopped it in 0.1 s with exit code 0. Rebuild and run it after changing it. Its base must have a C library at least as new as where the server was built: on Debian 12 a server built on Ubuntu 24.04 won't start (`GLIBC_2.38 not found`).

The port mapping: the systemd unit lets the server ask the router to forward its port (UPnP, PCP or NAT-PMP). The container passes `--no-port-map`, because a container has no router of its own to ask; publish the port with `-p` instead.
