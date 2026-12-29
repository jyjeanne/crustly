# Releasing Crustly

`.github/workflows/release.yml` does the work. Nothing is public before the three
archives (Linux x86_64 and arm64, Windows x64) are built, and tested on a clean
system. macOS has no archive and is not tested in CI: its users compile Crustly
from source.

## Release a version

1. In a pull request, set the version in `Cargo.toml` and `Cargo.lock`, and
   complete `CHANGELOG.md`. Write `docs/releases/v<version>.md` for the text of
   the release page.
2. Merge it, and wait until CI has passed on `master`.
3. Run **Actions > Release > Run workflow** on `master` with the version, or push
   the tag `v<version>`.

If a job fails, fix the cause or re-run the failed jobs. Until the `publish` job
has run, a draft release is the most there can be.

## Rehearse

Run the workflow with **rehearsal** on, from any branch. It goes as far as a
draft release named `rehearsal-…`, creates no tag, records no provenance and
publishes nothing. Delete
the draft afterwards. With **fail_platform** set, that build fails on purpose:
the run must then end without even a draft.

## Checks to do by hand

The workflow cannot do these. Do them when the TLS library, the Zig version or
the version of `llama-cpp-2` changes:

- an HTTPS call to a cloud provider on each system, once behind a proxy that has
  its own certificate;
- the speed of llama.cpp against the previous release, with the same model and
  machine: at most 5% slower;
- an install by someone new to Crustly: a first local answer in under 5 minutes,
  without the model download.

## crates.io

The `publish-crate` job uses [Trusted Publishing](https://crates.io/docs/trusted-publishing):
crates.io gives it a short-lived token, and no secret is stored. To set up once,
in the [settings of the crate](https://crates.io/crates/crustly/settings), add a
GitHub publisher:

| Field | Value |
|---|---|
| Repository owner | `jyjeanne` |
| Repository name | `crustly` |
| Workflow filename | `release.yml` |
| Environment | none |

A rehearsal does not test this job. If it fails, the GitHub release is already
public: fix the cause, then re-run the failed jobs.

## Package managers

`scripts/release/render_packages.py` writes the files from `SHA256SUMS`. A channel
is skipped, with a notice, as long as its secret does not exist.

| Channel | To set up once | Secret |
|---|---|---|
| Homebrew (Linux only) | Repository `jyjeanne/homebrew-tap`, with a first commit | `PACKAGES_TOKEN` |
| Scoop | Repository `jyjeanne/scoop-bucket`, with a first commit | `PACKAGES_TOKEN` |
| AUR | An AUR account that owns `crustly-bin` | `AUR_SSH_KEY`: a private key used for nothing else |

`PACKAGES_TOKEN` is a fine-grained token limited to these two repositories, with
read and write access to contents and pull requests. Homebrew and Scoop get a
pull request to merge; the AUR is updated directly.
