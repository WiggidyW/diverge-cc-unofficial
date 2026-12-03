# The cc-unofficial-agent image: the harness alone, Claude Code itself
# spawned per run — everything as root.
#
# The container proxy is NOT in this image. The host injects it at
# runtime, and it may not be up at all until a request comes — which
# is why the harness touches nothing of the proxy's until the proxy
# calls it: the install's cache at `POST /register`, the conversation
# and the MCP session at `POST /run`.
#
# The image ships NO Claude Code, for licensing reasons: the harness
# puts it in place itself when its agent is registered (see
# src/install). The first container of the image installs the latest
# version from npm and keeps it in the image's database; the others
# unpack that, so only a container that installs or checks for a
# newer version needs the npm registry reachable.
#
# tar and gzip, which pack and unpack the cached install, are the
# runner image's own: Debian ships both in every install.
#
# Build from THIS directory. The crate takes the Diverge SDK from
# crates.io, so the build needs the network and nothing beside this
# directory:
#
#     podman build -f Containerfile .
#
# Debian, deliberately: skills carry scripts, and scripts want a real
# distro underneath — apt, glibc, and a first-class Python — not
# musl's approximation of one. The runner is Debian UNSTABLE (sid),
# pinned by digest: the newest userland for skill scripts, frozen at
# a known image. The builder is the stock Debian-based rust image —
# any of them works, because sid's glibc is always at least as new as
# the builder's.
#
# Digests pinned from Docker Hub on 2026-08-29; sid shipped
# nodejs 24.19 and python3 3.14.7 on the pin date. Bump deliberately.

FROM docker.io/library/rust:1.98.0@sha256:271849e998ffce5776454bbf98c5dc21baafc854ff8e566197908d3aca9a81e8 AS build

WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY src src

# --locked: the versions the lockfile beside the crate resolved.
RUN cargo build --release --locked

# debian:sid, by digest.
FROM docker.io/library/debian:sid@sha256:c1acdb109bacb5adf0f2078892ac177ee2e2ce6f88e96c5b743998b5489d36a9

# The agent's world: node and npm for the Claude Code the harness
# installs at startup (sid's node is 24.x, past the >=22 engines
# floor), Python with pip and venv for skill scripts, git and curl
# because agentic work reaches for both, and CA certificates so TLS
# works at all.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        git \
        nodejs \
        npm \
        python3 \
        python3-pip \
        python3-venv \
    && rm -rf /var/lib/apt/lists/*

# Debian's PEP 668 guard refuses bare `pip install` into the system
# interpreter. This container IS the disposable environment that
# guard exists to protect elsewhere — skills installing their own
# dependencies inline is the point — so the guard stands down.
ENV PIP_BREAK_SYSTEM_PACKAGES=1

COPY --from=build /build/target/release/cc-unofficial-agent /usr/local/bin/cc-unofficial-agent

# The image's arguments schema and its description, read by the proxy.
COPY .diverge /.diverge

# The harness's own server, on the loopback: 8080, or whatever `PORT`
# names. Nothing is exposed — the proxy the host injects is the only
# thing that dials it, and it is beside it.

ENTRYPOINT ["/usr/local/bin/cc-unofficial-agent"]
