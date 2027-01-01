# The viewer's image. It builds nothing: `mise run image:build` puts the program and the page into
# target/image, which is the context. What is where is a promise (docs/viewer.md, As a container).
FROM --platform=linux/amd64 gcr.io/distroless/cc-debian13@sha256:d3060f1f46d2e4b2e11b5dfc1244df4402ec9f3e3cc2ecca5eae6bd1ee76890a
ARG VERSION=dev
ARG REVISION=unknown
LABEL org.opencontainers.image.title="hotwash-view" \
      org.opencontainers.image.description="Replays Arma 3 missions recorded with hotwash" \
      org.opencontainers.image.source="https://github.com/brainslush/hotwash" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0" \
      org.opencontainers.image.version="$VERSION" \
      org.opencontainers.image.revision="$REVISION"
COPY hotwash-view LICENSE-APACHE LICENSE-MIT /app/
COPY page /app/page
# A new volume takes these folders and their owner.
COPY --chown=65532:65532 data /data
ENV HOTWASH_RUNS=/data/runs \
    HOTWASH_MAPS=/data/maps \
    HOTWASH_PAGE=/app/page \
    HOTWASH_ADDRESS=0.0.0.0:8080
VOLUME /data
USER 65532:65532
EXPOSE 8080
# The start interval needs Docker 25; older ones ask every 30 s from the start.
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --start-interval=2s --retries=3 \
    CMD ["/app/hotwash-view", "--health"]
ENTRYPOINT ["/app/hotwash-view"]
