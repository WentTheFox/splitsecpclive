# syntax=docker/dockerfile:1

# The game server. The web app and its migrations have their own, in web/.

FROM rust:1-trixie AS server-build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY migrations migrations
# Shown in the build_info metric.
ARG SPLITSECPC_COMMIT=unknown
RUN SPLITSECPC_COMMIT="$SPLITSECPC_COMMIT" cargo build --release --locked

FROM gcr.io/distroless/cc-debian13:nonroot AS server
COPY --from=server-build /src/target/release/splitsecpclive /usr/local/bin/splitsecpclive
COPY LICENSE /usr/share/doc/splitsecpclive/LICENSE
USER 65532:65532
EXPOSE 31120/udp 31121/udp 31122/udp
ENTRYPOINT ["/usr/local/bin/splitsecpclive"]
CMD ["server"]
