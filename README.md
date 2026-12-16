# Frust CLI

A lightweight RSS/Atom feed aggregator and filter that generates static files served by any web server.

## Why

Most self-hosted feed readers run as a persistent web service requiring a port, a database, and ongoing maintenance. Frust takes a different approach: run it from cron, write static files, serve them with Nginx. No port to expose, no daemon to babysit, and low enough resource use to run on a home router.

## Features

- **Filtering** — include or exclude articles by keyword, phrase, or regex; scoped to title, summary, or content
- **Grouping** — aggregate multiple feeds into a single output file
- **Force mode** — scrape full article body from the source page using a CSS selector when the feed only provides a summary
- **Multiple export formats** — output file format is chosen by extension:

  | Extension | Format |
  |-----------|--------|
  | `.rss` / `.xml` | RSS 2.0 |
  | `.atom` | Atom 1.0 |
  | `.json` | JSON Feed 1.1 |
  | `.md` | Markdown with YAML frontmatter |
  | `.epub` | EPUB 3.0 (grouped long-read book) |

- **Split exports** — Markdown and JSON groups can be written as one file per article (`strategy: individual`) or per
  day (`strategy: daily`) instead of a single file, e.g. for an Obsidian vault

- **Lightweight** — written in Rust; pure-Rust dependencies (no OpenSSL, no zlib); runs on ARM MUSL
- **Stateless** — designed to run via `cron`, not as a background daemon
- **Privacy** — no telemetry; runs as a non-root user; source on [Codeberg](https://codeberg.org/slundi/frust) and [GitHub](https://github.com/slundi/frust)

## Installation

### From source

```bash
cargo install --path .
```

### Cross-compile for ARM devices

It can be useful to have Frust on router or NAS (e.g. Linksys WRT1200ACS, Banana Pi R3, Helios 4, Helios64) since they
may be always on.

```bash
# cargo-zigbuild + zig, provided by the Nix release shell (`nix develop .#release`)
just build-release-cross armv7-unknown-linux-musleabihf
```

The resulting binary at `target/armv7-unknown-linux-musleabihf/release/frust` is statically linked and has no runtime dependencies.

### OpenWrt package

OpenWrt (25.x and later, apk package manager) packages depend on the device's package arch:

```bash
just apk-arches                # list the supported OpenWrt archs and their Rust target
just apk aarch64_cortex-a53    # e.g. Banana Pi R3, GLiNet MT-6000 → dist/frust-<version>-r1_aarch64_cortex-a53.apk
```

On the router, `cat /etc/apk/arch` gives its arch.

Release packages are signed. Trust their key once, then install the package copied to the router:

```bash
wget -O /etc/apk/keys/frust.pem https://github.com/slundi/frust/releases/latest/download/frust-apk-key.pub.pem
apk add /tmp/frust-*.apk
```

A package built locally without a signing key is unsigned: install it with `apk add --allow-untrusted`
(add `--force-non-repository` if apk says the package "would be lost on next reboot").

To sign your own builds, create a key pair once and point `APK_SIGN_KEY` at the private key (keep it out of the
repository). `just apk` then also writes the public key to `dist/frust-apk-key.pub.pem`:

```bash
just apk-keygen ~/.config/apk-keys/frust.pem
export APK_SIGN_KEY=~/.config/apk-keys/frust.pem
just apk aarch64_cortex-a53
```

## Configuration

Copy and edit [`my-config.yaml`](my-config.yaml):

```yaml
output: /var/www/rss          # default output directory
base_url: https://example.org/rss  # public URL of `output`, for absolute feed links
data_dir: /var/lib/frust      # databases, keep it out of the web root
                              # (default: $XDG_STATE_HOME/frust, then
                              # ~/.local/state/frust, then /var/lib/frust)
timeout: 10                   # HTTP timeout in seconds
workers: 4                    # parallel fetch workers
retention: 30                 # days to keep articles (0 = forever)
media: false                  # download enclosures and inline images
media_max_size: 5242880       # max asset size in bytes

filters:
  - slug: no-ads
    expressions: [sponsored, advertisement]
    keep: false               # exclude matching articles

groups:
  - title: Tech               # title of the exported feed
    slug: tech                # optional, derived from the title
    output: /var/www/rss/tech.atom
    feeds:
      - title: "Example Blog"
        url: https://example.com/feed.xml
        page_url: https://example.com/
        content_mode: force   # default, no, brief, force or links_only
        selector: "article"   # CSS selector of the article body (force)
        filters: [no-ads]
  - title: Notes
    output: notes.md          # with a split strategy: the notes/ directory
    strategy: daily           # monolithic (default), individual or daily (.md/.json only)
    feeds:
      - title: "Example Journal"
        url: https://example.org/atom.xml
```

See [`my-config.yaml`](my-config.yaml) for a full example with all options.

## Usage

```bash
frust path/to/config.yaml
```

Typical cron entry (every 30 minutes, log to file):

```cron
*/30 * * * * /usr/local/bin/frust /etc/frust/config.yaml >> /var/log/frust.log 2>&1
```

## NixOS

The flake provides a NixOS module that writes the YAML config from Nix and runs frust periodically with a systemd
timer (the NixOS equivalent of the cron entry above).

```nix
# flake.nix
{
  inputs.frust.url = "git+https://codeberg.org/slundi/frust";

  outputs = { nixpkgs, frust, ... }: {
    nixosConfigurations.router = nixpkgs.lib.nixosSystem {
      modules = [
        frust.nixosModules.default
        ./configuration.nix
      ];
    };
  };
}
```

```nix
# configuration.nix
{
  services.frust = {
    enable = true;
    schedule = "*:0/30";              # every 30 minutes, systemd.time(7) format
    settings = {                      # any key of my-config.yaml, written as Nix
      base_url = "https://example.org/rss/";
      retention = 30;
      filters = [
        { slug = "no-ads"; expressions = [ "sponsored" "advertisement" ]; keep = false; }
      ];
      groups = [
        {
          title = "Tech";
          output = "tech.atom";       # relative to outputDir
          feeds = [
            { title = "Example Blog"; url = "https://example.com/feed.xml"; filters = [ "no-ads" ]; }
          ];
        }
      ];
    };
  };

  services.nginx = {
    enable = true;
    virtualHosts."example.org".locations."/rss/".alias = "/var/www/frust/";
  };
}
```

| Option | Default | Description |
|--------|---------|-------------|
| `enable` | `false` | Install the service and its timer |
| `package` | the flake's build | frust package to run |
| `settings` | `{ }` | Config, converted to YAML. `output` and `data_dir` are set by the two options below |
| `outputDir` | `/var/www/frust` | Generated feeds, served by the web server (mode `0755`) |
| `dataDir` | `/var/lib/frust` | Private databases (mode `0700`); the build fails if it is inside `outputDir` |
| `schedule` | `hourly` | When to run, in `systemd.time(7)` calendar format |
| `randomizedDelay` | `5m` | Random delay added to each run, so sources aren't all hit on the hour |
| `logLevel` | `info` | `RUST_LOG` directive, e.g. `frust_feed=debug,warn` |
| `user` / `group` | `frust` | Account running frust; created only when left to `frust` |
| `configFile` | read-only | Path of the generated YAML |

The service is sandboxed: it can only reach the network and write to `outputDir` and `dataDir`. A missed run (e.g.
the device was off) is caught up at the next boot.

```bash
sudo systemctl start frust.service   # run now, returns when frust exits
journalctl -u frust                  # logs
systemctl list-timers frust          # next scheduled run
```

### Testing the module

```bash
nix flake check                                     # everything below
nix build .#checks.x86_64-linux.module-eval         # fast: evaluates the module, validates the generated YAML
nix build .#checks.x86_64-linux.module-vm           # boots a VM, runs frust against a local feed served by nginx
```

The VM test needs no internet access. It is much faster with KVM (`/dev/kvm`).
