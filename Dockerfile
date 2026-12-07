FROM rust:1.100-slim-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p openworks-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/openworks-server /usr/local/bin/openworks-server
WORKDIR /srv
ENV DEMO_MODE=1 \
    OPENWORKS_ADDRESS=0.0.0.0:8080 \
    OPENWORKS_FILES=/srv/files
EXPOSE 8080
CMD ["sh", "-c", "openworks-server migrate && exec openworks-server serve"]
