# Managed by connector-doctor from tools/connector-doctor/templates/Dockerfile.
# Remove this header to maintain the file by hand.
#
# Build from the repository root, because the connector uses workspace crates:
#   docker build -f {{rel_dir}}/Dockerfile -t {{docker_repository}}:{{version}} .

FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p {{package}} --bin {{binary}}

# Airbyte runs the connector through a shell, so the runtime image needs /bin/sh.
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 1000 --create-home airbyte
COPY --from=build /src/target/release/{{binary}} /usr/local/bin/{{binary}}
ENV AIRBYTE_ENTRYPOINT="/usr/local/bin/{{binary}}"
ENTRYPOINT ["/usr/local/bin/{{binary}}"]
LABEL io.airbyte.name="{{docker_repository}}"
LABEL io.airbyte.version="{{version}}"
USER airbyte
