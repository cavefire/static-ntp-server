FROM rust:alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM alpine:3.22
RUN apk add --no-cache jq
COPY --from=build /src/target/release/sns /usr/bin/sns
COPY run.sh /run.sh
RUN chmod +x /run.sh
CMD ["/run.sh"]
