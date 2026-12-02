# Dedicated server samples

Samples for running `axcenity-server` as a service (engineering audit EA07-12). They are starting points to copy, not something Axcenity publishes. How the server behaves is in `docs/architecture/networking.md`.

| File | What it is |
|---|---|
| `axcenity-server.service` | A systemd unit: runs as its own user, keeps its certificate and saves in `/var/lib/axcenity-server`, logs JSON to the journal, answers `GET /health` on 127.0.0.1:8080, and stops cleanly on `systemctl stop`. |
| `egg-axcenity-server.json` | A Pelican Panel egg (Admin > Eggs > Import) on the `ghcr.io/pelican-eggs/yolks:ubuntu` image (Ubuntu 24.04). Upload the Linux `axcenity-server` and the game to the server's files. It serves on the primary allocation (UDP for play and TCP on the same number for connect tokens: Wings publishes both), waits for `[READY]`, stops with SIGINT, and sets the game, tick rate, RCON, master server URL and rooms (`AXC_SERVER_MODE`, default `instanced`, or `single` for one world; `AXC_MAX_ROOMS`, `AXC_PLAYERS_PER_ROOM`, `AXC_IDLE_ROOM_TIMEOUT`) through `AXC_*` variables. RCON listens inside the container unless its port is given as `0.0.0.0:PORT` with an additional allocation. Not yet run on a real panel. |
| `Dockerfile` | A container around a server you built (`cargo build --release -p axcenity-server`), with the game mounted at `/game`, a `/data` volume, Docker's `HEALTHCHECK` on `/health`, and JSON logs. `docker stop` stops it cleanly. |

The unit and the Dockerfile pass `--log-format json` and `--health`. They're checked by the server's test `the_service_samples_use_only_flags_the_server_takes`, and the egg by `the_pelican_egg_starts_the_server_with_flags_and_variables_it_takes`: each fails if a flag or variable they use is renamed. The Dockerfile's image was run once by hand on 2026-12-01 (with the package install left out, which the cloud can't reach): `/health` answered, the logs were JSON, and `docker stop` stopped it in 0.1 s with exit code 0. Rebuild and run it after changing it. Its base must have a C library at least as new as where the server was built: on Debian 12 a server built on Ubuntu 24.04 won't start (`GLIBC_2.38 not found`).

The port mapping: the systemd unit lets the server ask the router to forward its port (UPnP, PCP or NAT-PMP). The container passes `--no-port-map`, because a container has no router of its own to ask; publish the port with `-p` instead.
