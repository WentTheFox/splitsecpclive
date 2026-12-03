# syntax=docker/dockerfile:1

# The web app, as one image (context: web/). Configuration comes from the environment.
#   docker run IMAGE                    serves (health check: GET /up)
#   docker run IMAGE migrate --force    applies the migrations, which also hold the game server's tables

# The frontend is the same for every architecture, so it is built on the builder's own.
FROM --platform=$BUILDPLATFORM node:24-trixie-slim AS frontend
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY vite.config.ts tsconfig.json ./
COPY resources resources
COPY public public
RUN npm run build

FROM rust:1-trixie AS backend
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY database database
RUN cargo build --release --locked && mkdir -p /out/storage/app /out/storage/logs

FROM gcr.io/distroless/cc-debian13:nonroot
ENV APP_NAME=splitsecpclive \
    APP_ENV=production \
    APP_DEBUG=false \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000
# public/, resources/ and storage/ are found from the working directory.
WORKDIR /app
COPY --from=backend /app/target/release/splitsecpclive-web /usr/local/bin/splitsecpclive-web
COPY --from=frontend /app/public public
COPY resources/views resources/views
COPY --from=backend --chown=65532:65532 /out/storage storage
COPY LICENSE.md /usr/share/doc/splitsecpclive-web/LICENSE.md
USER 65532:65532
EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/splitsecpclive-web"]
