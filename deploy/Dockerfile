# Rusted in a container. From the repository's top folder:
#   docker build -f deploy/Dockerfile -t rusted .
#   docker run -it -p 19132:19132/udp -p 19132:19132/tcp -v rusted:/server rusted
FROM rust:1-slim-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends git build-essential
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY data data
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN useradd -r -d /server rusted && mkdir /server && chown rusted /server
COPY --from=build /src/target/release/rusted /usr/local/bin/rusted
COPY --from=build /src/data /opt/rusted/data
USER rusted
# Worlds, players, plugins and server.properties live here: keep it on a volume.
WORKDIR /server
VOLUME /server
EXPOSE 19132/udp 19132/tcp
# The server reads its structure templates from ./data.
CMD ["sh", "-c", "ln -sfn /opt/rusted/data data && exec rusted"]
