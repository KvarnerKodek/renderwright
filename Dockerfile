FROM node:22-bookworm-slim AS viewer
WORKDIR /rw
COPY viewer viewer
RUN cd viewer && npm ci --no-audit --no-fund && npm run build

FROM node:22-bookworm-slim AS chrome
ENV PLAYWRIGHT_BROWSERS_PATH=/ms-playwright
COPY tools/chromium.sh /chromium.sh
RUN cp -r "$(dirname "$(bash /chromium.sh)")" /chrome

FROM rust:1-slim-bookworm AS server
WORKDIR /rw
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN cargo build --release --locked -j 2 -p renderwright-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl fontconfig libasound2 libatk-bridge2.0-0 libatk1.0-0 libcups2 libdbus-1-3 \
      libdrm2 libgbm1 libnspr4 libnss3 libpango-1.0-0 libcairo2 libxcomposite1 libxdamage1 \
      libxfixes3 libxkbcommon0 libxrandr2 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=chrome /chrome /opt/chrome
RUN ! ldd /opt/chrome/chrome-headless-shell | grep 'not found'
COPY --from=server /rw/target/release/renderwright-server /usr/local/bin/
COPY --from=viewer /rw/viewer/dist /srv/viewer
COPY fixtures/application /srv/specs
RUN useradd --system --uid 10001 --create-home --shell /usr/sbin/nologin renderwright
USER renderwright
ENV RENDERWRIGHT_ROOT=/srv/specs RENDERWRIGHT_CHROME=/opt/chrome/chrome-headless-shell \
    RENDERWRIGHT_VIEWER=/srv/viewer RENDERWRIGHT_ADDR=0.0.0.0:8097
EXPOSE 8097
CMD ["renderwright-server"]
