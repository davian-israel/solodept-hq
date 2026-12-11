# --- build ---
FROM rust:1-slim-bookworm AS build
WORKDIR /app
# cache dependencies
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main(){}" > src/main.rs && cargo build --release \
 && rm -rf src target/release/deps/solodept_hq* target/release/solodept-hq* target/release/.fingerprint/solodept-hq-*
COPY src ./src
COPY schema.sql MARKETING.md ./
COPY static ./static
# make sure cargo rebuilds the real crate, not the cached placeholder
RUN touch src/main.rs && cargo build --release

# --- run ---
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
 && useradd -r -u 10001 app
COPY --from=build /app/target/release/solodept-hq /usr/local/bin/solodept-hq
USER app
ENV PORT=8080
EXPOSE 8080
CMD ["solodept-hq"]
