# Contributing to pumpface

Thank you for helping. pumpface runs as a service from boot and is installed from the LemcheNET apt
repository, so it is treated as supply-chain software: every change is reviewed, signed, certified and
checked before it reaches `main`, and nothing reaches a release without the same checks.

**Security problems are not issues.** Report them privately as described in
[SECURITY.md](SECURITY.md).

For anything larger than a fix, open an issue first, so we can agree on the approach before you
spend time on it.

## Set up once

1. **Sign your commits.** `main` accepts only signed commits. An SSH key works; see
   [Set up commit signing](https://github.com/LemcheNET/git-dco#set-up-commit-signing) in the
   git-dco README. GitHub must show your commits as **Verified**.
2. **Sign off your commits** with `git commit -s`. The `Signed-off-by:` line certifies the
   [Developer Certificate of Origin](https://developercertificate.org/): that you wrote the change
   or have the right to submit it under this repository's MIT licence. If an AI assistant helped,
   you have reviewed what it wrote and take responsibility for it; pull requests opened by an agent
   or a bot are certified by a maintainer with `git dco <pr>`.
3. Install Rust, `shellcheck`, `cargo-deny` and what the designer needs; see
   [README.md](README.md#usage). Fuzzing needs a nightly compiler and `cargo-fuzz`.

## Make the change

- No new library or runtime dependency without an issue first. `make audit` must pass.
- Add or change a test for every behaviour you change. Tests never touch the real panel, the services
  or your own layout.
- Anything that reads data from outside gets a fuzz target in `fuzz/`.
- Update `README.md` in the same pull request. In its **Status** section, say what you tested, how
  and when, and mark what you did not test as untested.

What must stay true in pumpface:

- **`unsafe` code is forbidden**, except in the designer's `view.rs`, where Qt needs it.
- **Broken input never stops the daemon.** It reports the mistake and keeps the layout before.
- **The daemon stays locked up.** Do not loosen `packaging/pumpfaced.service` without an issue.
- **Never disconnect and reconnect the panel in software:** it stays dark until its cable is pulled.
- **The login screen must appear whether pumpface works or not.**
- Installing the package starts nothing; `pumpface-setup on` does.

Run the same checks as CI before you push:

```sh
make test        # formatting, clippy, the tests, then shellcheck
make audit       # known holes, licences and origin of the libraries
make fuzz        # when you changed something that reads data
make deb         # optional: build the .deb (needs nfpm)
```

## Open the pull request

Push a branch and open a pull request to `main`. It can merge when:

| Check | What it runs |
| :-- | :-- |
| `dco` | every commit has a `Signed-off-by:` line |
| `test`, `test (oldest Rust)` | `make test`; the tests without the designer on the oldest Rust in `Cargo.toml` |
| `audit` | `make audit` |
| `fuzz` | every fuzz target for a minute |
| `Build and smoke-test .deb` | builds the package, installs it with apt, draws a picture with both programs, starts the service, purges it |
| `dependency-review` | no new dependency with a known vulnerability or a non-open-source licence |
| CodeQL: `analyze (actions)`, `analyze (python)`, `analyze (rust)` | code scanning, no new error or high-severity alert |
| SonarQube Cloud | the quality gate on new code |

The branch rules also require signed commits, a linear history (squash or rebase, no merge
commits) and resolved conversations.

Forgot a sign-off? `git rebase --signoff origin/main && git push --force-with-lease`.

## Workflows and dependencies

- Every action is pinned to a full commit SHA with its version in a comment
  (`uses: actions/checkout@<sha> # v7.0.1`); the repository refuses unpinned actions. Dependabot
  proposes updates weekly.
- Give a workflow the least permissions it needs, at job level. Only the `Publish release` job
  may write, and it runs nothing but pinned GitHub actions and `gh`.
- A tool a workflow downloads is pinned to a version and checked against its sha256, like nfpm in
  `release.yml`.

## Releasing (maintainers)

Raise `VERSION` in a pull request. When it reaches `main`, the `Release` workflow builds the
`.deb`, attests its build provenance, creates the immutable release `v<VERSION>` and adds it to the
apt repository. Version 0.0.0 is never released. Release tags cannot be moved or deleted. [SECURITY.md](SECURITY.md) explains how to
verify a release.
