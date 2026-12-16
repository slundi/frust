# --- Release settings (used by release.just) ---
# Main binary: Docker entrypoint, and its package version must match the tag
binary_name := "frust"

# Prefix of the release archives
release_name := "frust"

# Binaries shipped in every archive
binaries := "frust"

# Cargo packages packaged as .deb ("" = no .deb)
deb_packages := "frust-feed"

# Arguments each binary is run with to smoke-test it ("" = don't run)
smoke_args := "--version"

# Codeberg release config (publishing needs CODEBERG_TOKEN)
codeberg_api := "https://codeberg.org/api/v1"
codeberg_repo := "slundi/frust"

# GitHub release config (publishing needs `gh auth login`)
github_repo := "slundi/frust"

# Remotes a release tag is pushed to
release_remotes := "Codeberg GitHub"

# Targets cross-built locally via `cargo zigbuild` for releases (zig is the C
# compiler + linker for every target, no containers needed). Each one must also
# be listed in `releaseToolchain` in flake.nix. Darwin targets can't be
# cross-built from Linux: run the manual GitHub release workflow.
release_targets := "x86_64-unknown-linux-musl aarch64-unknown-linux-musl i686-unknown-linux-musl armv7-unknown-linux-musleabihf arm-unknown-linux-musleabihf x86_64-pc-windows-gnu"

# Linux targets also packaged as .deb. ARMv6 (arm-unknown-linux-musleabihf) is
# left out: its .deb would clash with the armv7 one (both are Debian `armhf`).
deb_targets := "x86_64-unknown-linux-musl aarch64-unknown-linux-musl i686-unknown-linux-musl armv7-unknown-linux-musleabihf"

# OpenWrt .apk package name ("" = no .apk). It ships `binaries` in /usr/bin.
apk_package := "frust"

# OpenWrt package archs packaged as .apk by `package-all` (`just apk-arches`
# lists them all, `just apk ARCH` builds any one of them).
apk_arches := "x86_64 aarch64_generic aarch64_cortex-a53 aarch64_cortex-a72 aarch64_cortex-a76 arm_cortex-a7_neon-vfpv4 arm_cortex-a9_vfpv3-d16 arm_cortex-a15_neon-vfpv4"

# Docker Hub image ("" = no image; publishing needs `podman login docker.io`)
docker_image := "docker.io/slundi/frust"

# Image platforms as `docker-platform=rust-target`. Each target must also be in
# `release_targets`. linux/386 is left out: distroless has no 386 base image.
docker_platforms := "linux/amd64=x86_64-unknown-linux-musl linux/arm64=aarch64-unknown-linux-musl linux/arm/v7=armv7-unknown-linux-musleabihf"

# --- Development ---

# Build the project in debug mode
build:
    cargo build

# Run the project
run *args:
    cargo run -- {{args}}

# Watch for changes and run (requires cargo-watch)
watch:
    cargo watch -x run

# --- Quality Control ---

# Run all tests
test:
    cargo nextest run

# Run a full health check (Vulnerabilities, Unmaintained crates, Licenses, Unused Deps)
health-check:
    cargo deny check
    cargo machete

# Report direct dependencies with a newer release available (informational, never fails)
outdated:
    cargo outdated --root-deps-only --exit-code 0

# Run clippy with strict warnings
lint:
    cargo clippy --all-targets --all-features -- -D warnings

# Format all code
fmt:
    cargo fmt --all

# Run all pre-commit hooks manually on all files
check:
    prek run --all-files

# Force update hooks
update-hooks:
    prek autoupdate

# Run gitleaks to scan for secrets
scan-secrets:
    gitleaks detect --verbose --redact

# Check that overall line coverage meets the 80% threshold
# BASE is accepted for interface compatibility with CI (e.g.: just coverage-check master)
coverage-check BASE="master":
    cargo llvm-cov --lcov --output-path lcov.info
    cargo llvm-cov report --fail-under-lines 80

# --- Cleanup ---

# Clean build artifacts
clean:
    cargo clean

# --- CI ---

# Run the complete CI pipeline (use this when already inside `nix develop`)
ci-all: fmt lint test health-check scan-secrets

# Run the complete CI pipeline via Nix devshell — no docker/podman needed
# Equivalent to what Woodpecker and Forgejo Actions run in containers
ci-local:
    nix develop --command just fmt
    nix develop --command just lint
    nix develop --command just test
    nix develop --command just health-check
    nix develop --command just scan-secrets
    @echo "All CI checks passed!"

# Run a quick subset (format + lint + test) — fast feedback loop
ci: fmt lint test
    @echo "Quick checks passed!"

# --- Changelog ---

# Generate or update CHANGELOG.md from conventional commits
changelog:
    git cliff -o CHANGELOG.md
    @echo "CHANGELOG.md updated — commit it before tagging"

# Preview changelog entries for commits not yet in a release
changelog-unreleased:
    git cliff --unreleased

# --- Release ---
# tag, build-release, package, deb, package-all, release, docker-* (see release.just)
import 'release.just'
