# syntax=docker/dockerfile:1

# Two images: `server` (the game server) and `migrate` (the web app, only to run its database migrations).

FROM rust:1-trixie AS server-build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
# Shown in the build_info metric.
ARG SPLITSECPC_COMMIT=unknown
RUN SPLITSECPC_COMMIT="$SPLITSECPC_COMMIT" cargo build --release --locked

FROM rust:1-trixie AS migrate-build
WORKDIR /src
COPY web/Cargo.toml web/Cargo.lock web/build.rs ./
COPY web/src src
COPY web/database database
RUN cargo build --release --locked

FROM gcr.io/distroless/cc-debian13:nonroot AS server
COPY --from=server-build /src/target/release/splitsecpclive /usr/local/bin/splitsecpclive
COPY LICENSE /usr/share/doc/splitsecpclive/LICENSE
USER 65532:65532
EXPOSE 31120/udp 31121/udp 31122/udp
ENTRYPOINT ["/usr/local/bin/splitsecpclive"]
CMD ["server"]

FROM gcr.io/distroless/cc-debian13:nonroot AS migrate
COPY --from=migrate-build /src/target/release/splitsecpclive-web /usr/local/bin/splitsecpclive-web
WORKDIR /app
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/splitsecpclive-web"]
CMD ["migrate", "--force"]
