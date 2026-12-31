# Branching and release workflow

Branch policy for this fork (established 2026-12-31). **Read this before any git work.** The same rule is repeated at the top of `AGENTS.md` / `CLAUDE.md` so every new session sees it immediately.

## Branches

| Branch | Role | How it changes |
|---|---|---|
| `main` | Upstream mirror only. | Fast-forwarded via GitHub's **Sync fork** from upstream `s1dashu/quiet-md`; protected on GitHub (see below). Never contains our changes. |
| `feat/space-rail` | Our single development branch. | Our commits and merges of `main` into it. All development and testing happen here. |
| `stable` | Our stable/release branch. | Only merges from `feat/space-rail` after testing. Packaging and releases are built from here. |

The former `research/s3-sync-and-spaces` branch was fully contained in `feat/space-rail`; it was removed after that check. Its research notes remain under `docs/research/`. Do not recreate a second long-lived development branch.

## Non-negotiable rules

1. **Never merge our work into `main`.** `main` is only for pulling in original-project changes. No commits, merges, cherry-picks, rebases, pull requests or pushes of our work to `main`.
2. **Upstream flows one way:** upstream → `main` → `feat/space-rail` → `stable`. When absorbing upstream into our work, merge `main` into `feat/space-rail`; never merge `feat/space-rail` or `stable` into `main`.
3. **Develop only on `feat/space-rail`.** Do not develop on `main` or `stable`, and do not create extra feature branches unless the user explicitly asks (then merge back and delete).
4. **`stable` is promoted only after testing.** Merge `feat/space-rail` into `stable` when the user confirms the change is tested/stable or asks for a release. Packaging and releases use `stable`, never `main`.
5. **Keep this policy visible.** Whenever the workflow changes, update this file, `AGENTS.md` and `CLAUDE.md` together; `AGENTS.md` and `CLAUDE.md` must remain byte-identical.

## Workflow

### 1. Pull upstream updates into development

```sh
# On GitHub: open the fork and use Sync fork → Update branch so origin/main fast-forwards from s1dashu/quiet-md.
git fetch origin
git checkout main
git pull --ff-only origin main   # main stays upstream-only; direct pushes are rejected by protection
git checkout feat/space-rail
git merge main                    # resolve conflicts on feat/space-rail, never on main
```

Currently only `origin` is configured and `origin/main` mirrors `s1dashu/quiet-md`; update it with GitHub's Sync fork (allowed by the protection's Allow fork syncing rule). Never push our work to `main`.

### 2. Develop and test on `feat/space-rail`

```sh
git checkout feat/space-rail
# edit, build, run and test here
```

On the current Mac (2026-12-31) only the Xcode Command Line Tools are installed, so there is no `metal` compiler, and cargo is not on the default PATH. Build and launch the preview with:

```sh
export PATH="$HOME/.rustup/toolchains/1.100.1-aarch64-apple-darwin/bin:$PATH"
cargo build --profile quick --bin quiet_md --features gpui_platform/runtime_shaders
PREVIEW_PROFILE=quick scripts/preview.sh
```

### 3. Promote tested work to `stable`

```sh
git checkout stable
git merge feat/space-rail
git push origin stable
```

### 4. Package or release from `stable`

Check out `stable`, run the checks and packaging/release steps from that branch, and build from `stable` only. This fork's rule overrides the upstream `release/<version>` instructions in [`RELEASE.md`](RELEASE.md). Never release from `main` or from an untested `feat/space-rail` state.

## Conflict rules

- Resolve `main` → `feat/space-rail` conflicts on `feat/space-rail`, preserving both the upstream fix and our branch behavior; never resolve them by merging our changes into `main`.
- Resolve `feat/space-rail` → `stable` conflicts on `stable`.
- Never force-push `main` or rewrite its history away from upstream. It should stay a fast-forward mirror.

## GitHub safeguards

`main` is protected on GitHub by the classic rule `main` (created 2026-12-31; visible at https://github.com/gtycoder/quiet-md/settings/branches):

- **Lock branch** — read-only: pushes and merges into `main` are rejected for everyone, including the repository owner.
- **Allow fork syncing** — GitHub's Sync fork can still fast-forward `main` from upstream `s1dashu/quiet-md`.
- **Do not allow bypassing the above settings** — the rule applies to admins too.
- Force pushes and deletions are disabled, and pull requests from our branches must never target `main`.

Any pull request for our work targets `feat/space-rail` or `stable`, never `main`.
