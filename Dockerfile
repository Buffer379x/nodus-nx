# Oberfläche
FROM node:24-alpine AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --ignore-scripts --no-audit --no-fund
COPY web/ ./
RUN npm run check && npm run build

# Server, statisch gegen musl
FROM rust:1-alpine AS server
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
COPY --from=web /web/dist web/dist
RUN cargo build --release --locked && strip target/release/nodus-nx

FROM alpine:3 AS base
RUN apk add --no-cache ca-certificates tzdata

FROM scratch
COPY --from=base /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=base /usr/share/zoneinfo /usr/share/zoneinfo
COPY --from=server /src/target/release/nodus-nx /nodus-nx
COPY LICENSE LICENSES/ /licenses/
ENV PATH=/
EXPOSE 8420
VOLUME /data
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD ["/nodus-nx", "healthcheck"]
ENTRYPOINT ["/nodus-nx"]
