# Distroless multi-arch image for frust.
#
# Built from pre-compiled static MUSL binaries (not from source), so the build
# is fast and the image stays tiny. The build context is dist/docker/, which
# `just docker-context VERSION` fills with `frust-linux-$TARGETARCH`
# (amd64, arm64, arm) taken from dist/ or the GitHub release.
#
# There is no RUN step, so foreign platforms build without QEMU emulation.
#
# Build locally for the host platform:
#     just docker-smoke v1.2.3
#
# Build multi-arch and push to Docker Hub:
#     just docker-publish v1.2.3

FROM gcr.io/distroless/static-debian12:nonroot

ARG TARGETARCH
COPY frust-linux-${TARGETARCH} /usr/local/bin/frust

USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/frust"]
