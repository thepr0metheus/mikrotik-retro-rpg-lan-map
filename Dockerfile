# The map in a container: one static binary that serves the page and reads the router, and the same binary as the container watcher.
#
# Built here from the source in one go, as compose.example.yaml does (README, Deploying): the compiler's stage, then Alpine with the binary.

# --- the server: one static binary, by the compiler rust-toolchain.toml names ---------------------
FROM rust:1.100.0-alpine AS build
# The file names clippy and rustfmt for the Mac; here the image's own compiler is all there is to ask for.
ENV RUSTUP_TOOLCHAIN=1.100.0
# The compiler links through the image's gcc, which comes without musl's start files and headers; ring builds its C with them too.
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build --release --locked -p lan-map

# --- the service ---------------------------------------------------------------------------------
FROM alpine:3
# Alpine's fixes come out sooner than a new base image: each build takes them.
RUN apk upgrade --no-cache
WORKDIR /app

# The commit this image is: git archive writes it into VERSION, and /healthz names it.
# No commit in it means the code did not come by git archive — the build stops.
COPY VERSION ./VERSION
RUN if grep -q 'Format' VERSION; then echo "VERSION holds no commit: copy the code with git archive" >&2; exit 1; fi

COPY --from=build /src/target/release/lan-map ./lan-map
COPY web ./web
COPY config ./config

# An ordinary user by default. A compose file may run the map as the owner of data/, so the snapshot and the layout there stay editable
# by that owner.
USER 1000:1000
EXPOSE 8080

# The port comes from the same variable the map reads.
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s CMD ["/app/lan-map", "healthcheck"]

CMD ["/app/lan-map"]
