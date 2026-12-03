# The Axcenity dedicated server in a container (EA07-12): a sample to start
# from, not an image Axcenity publishes.
#
# Build the server, put its license files beside it, then build the image
# from that folder:
#
#   cargo build --release -p axcenity-server
#   cp LICENSE NOTICE THIRD_PARTY_LICENSES.txt target/release/
#   docker build -f packaging/server/Dockerfile -t my-game-server target/release
#
# An image is a copy of the server: its license, notices and the licenses of
# the libraries built into it go in it (/usr/share/doc/axcenity-server).
#
# Run it with the game (a project folder or a .axgame) mounted at /game and
# a volume for its certificate and players' saves:
#
#   docker run -d --name my-game -p 47800:47800/udp -p 47800:47800/tcp \
#     -v /srv/my-game:/game:ro -v my-game-data:/data my-game-server
#
# `docker stop` sends SIGTERM: players are told "The server is shutting
# down.", their data is saved, and the server exits within a frame.
# The base needs a C library at least as new as the machine that built the
# server: Ubuntu 24.04 matches the release builds and most build machines
# (Debian 12's is too old for them).
FROM ubuntu:24.04

# curl only answers the health check below.
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home-dir /data --shell /usr/sbin/nologin axcenity \
    && mkdir -p /data /game \
    && chown axcenity /data

COPY axcenity-server /usr/local/bin/axcenity-server
COPY LICENSE NOTICE THIRD_PARTY_LICENSES.txt /usr/share/doc/axcenity-server/

USER axcenity
VOLUME /data
ENV AXCENITY_SAVE_DIR=/data/saves
# The game port: UDP for play, TCP for connect tokens.
EXPOSE 47800/udp 47800/tcp

# A container has no router to ask (--no-port-map); the health check is
# for Docker's HEALTHCHECK and a load balancer's probes on 8080, which
# `-p` leaves unpublished unless you add it.
HEALTHCHECK --interval=15s --timeout=3s --start-period=30s \
    CMD curl -fsS http://127.0.0.1:8080/health || exit 1
STOPSIGNAL SIGTERM
ENTRYPOINT ["axcenity-server", "/game", "--port", "47800", "--data", "/data", "--no-port-map", "--health", "0.0.0.0:8080", "--log-format", "json"]
