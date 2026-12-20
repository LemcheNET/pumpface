# Security policy

pumpface runs a background service from boot, reads files and answers from other programs, and takes over
a display. People install it from the [LemcheNET apt repository](https://products.lemche.net/#apt). A
flaw in it can reach every computer it is installed on, so it is treated as supply-chain software.

## What the service may do

`pumpfaced` has a user of its own that exists only while it runs. It has no capabilities, no devices and
a read-only system, and reaches only this computer's own network address, for OpenLinkHub. The display
reaches it as an open file from `pumpface-broker`, and only from members of the group `pumpface`.
A layout holds data only and cannot run commands.

## Reporting a vulnerability

Report it privately through
[GitHub's private vulnerability reporting](https://github.com/LemcheNET/pumpface/security/advisories/new),
not in a public issue or pull request. You will get an answer within a week. Fixes are released as
a new version, with a GitHub security advisory.

## Supported versions

Only the latest release gets fixes.

## Verifying a release

Every `.deb` comes from the `Release` workflow on `main`, never from a laptop:

- the release is immutable: its tag and files cannot be changed after it is published;
- the `.deb` has a build provenance attestation, which you can check with the GitHub CLI (2.49 or later):

  ```sh
  gh release download <tag> --repo LemcheNET/pumpface --pattern '*.deb'
  gh attestation verify pumpface_*_amd64.deb --repo LemcheNET/pumpface
  ```

- `SHA256SUMS` in each release lists the checksums;
- the apt repository is signed; `apt` checks the signature against the key the
  `lemchenet-archive-keyring` package installs.

## How the repository is protected

- `main` takes changes only through pull requests, with signed commits that carry a DCO sign-off,
  a linear history, and passing tests, fuzzing, library audit, package build, CodeQL, dependency review and SonarQube Cloud
  checks. Release tags `v*` cannot be moved or deleted.
- Secret scanning with push protection, Dependabot alerts and security updates, and weekly
  Dependabot updates of the pinned actions and the Rust libraries.
- Every action is pinned to a commit SHA, and workflow tokens are read-only unless a job needs
  more. Only the job that publishes the release can write.
- [OpenSSF Scorecard](https://scorecard.dev/viewer/?uri=github.com/LemcheNET/pumpface) and
  [SonarQube Cloud](https://sonarcloud.io/project/overview?id=LemcheNET_pumpface) check the repository
  continuously.
