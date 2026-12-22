---
name: highwater-publish
description: "Publish a new Highwater release: pick the version, draft the CHANGELOG entry, bump the version files, push the tag, then watch GitHub Actions build the files and publish the release. Use when the user says 'publish a release', 'cut a release', 'release a new version', 'tag a release', 'draft the release' or 'is the changelog published' in this repo."
---

# Publish a Highwater release

Releases `jparkerweb/highwater`. You prepare the version and push a `vX.Y.Z` tag. The tag starts
`.github/workflows/release.yml`, which tests and builds on Windows, macOS (arm64 and x64) and Linux,
drafts the release with the top `CHANGELOG.md` entry as its notes, attaches the files, and publishes it.

Run commands in bash (Git Bash on Windows). Never use em dashes in anything you write here.

## 1. Preflight

```bash
git status --porcelain
git branch --show-current
git fetch origin --tags
git status -sb
gh release list --repo jparkerweb/highwater --limit 100 --json tagName,isDraft
```

- Stop if the tree has uncommitted changes or the branch isn't `main`. Say what you found and let the
  user decide. Don't stash, commit or switch for them.
- If `main` is behind, run `git pull --ff-only`. If it has diverged, stop and say so.
- If `main` has unpushed commits, list them: the release will push them too.
- If a `gh` or `git` command fails, stop and show the error. Don't read a failure as "no releases".

## 2. Find the version

Compare as numbers, never as text (0.10.0 is newer than 0.9.0):

- **Changelog version**: the first `## vX.Y.Z` heading in `CHANGELOG.md`.
- **Released version**: the highest tag among releases that aren't drafts, or none.

| Situation | Go to |
|---|---|
| Changelog is ahead, and its tag doesn't exist | Step 4 |
| Changelog is ahead, but its tag is already on GitHub | An earlier run failed or is still going. See "If the run fails" |
| Changelog matches the release, and there are commits since that tag | Step 3 |
| Changelog matches the release, no commits since | Say there's nothing to publish, and stop |

## 3. Draft the new entry

1. Read what changed: `git log vLAST..HEAD --oneline` and `git diff vLAST..HEAD`. Read the diff, since
   commit messages can leave things out.
2. Propose a version. While Highwater is 0.x: a minor bump for features or breaking changes, a patch
   bump for fixes only.
3. Add the entry above the previous one, in the same style:
   - Heading `## vX.Y.Z (YYYY-MM-DD)`, with today's date.
   - Sections in the order `### Added`, `### Changed`, `### Fixed`. Leave out empty ones.
   - One plain sentence or two per bullet, about what a person can now do or no longer trips over.
     Leave out internal changes, and changes to the web page in `docs/`.
   - Claim only what the diff shows. Don't say a system or provider is tested unless the user says so.
4. Run `bash scripts/set-version.sh X.Y.Z` (the date defaults to today). It sets `version` in `Cargo.toml`, `version` and `date` in `version.json`, and updates `Cargo.lock`, then checks them against `CHANGELOG.md`.
   Check with `git diff Cargo.lock` that only Highwater's own version changed.

Don't commit yet.

## 4. Check

```bash
bash scripts/release-notes.sh vX.Y.Z
cargo test --lib --locked
```

The script prints the exact release notes, and fails if `CHANGELOG.md`, `Cargo.toml`, `Cargo.lock`
and `version.json` disagree. Fix any failure before going on. If the date isn't today, offer to update it in both
`CHANGELOG.md` and `version.json`.

## 5. Ask

Show the user:

- the last released version and the new one
- the notes, exactly as the script printed them
- the commits that will be pushed
- that a yes commits any release edits, pushes `main` and the tag, and publishes a **public** release

Wait for a clear yes. If they want changes, make them and repeat step 4. Asking to "publish a release"
starts this skill, but isn't the yes for this step.

## 6. Publish

If there are release edits, commit only those files, with no Co-Authored-By line:

```bash
git add CHANGELOG.md Cargo.toml Cargo.lock version.json
git commit -m "Release vX.Y.Z"
```

Push `main` first, and the tag only once that has worked:

```bash
git push origin main
git tag -a vX.Y.Z -m "Highwater vX.Y.Z"
git push origin vX.Y.Z
```

Find the run for this tag. If the list is empty, wait a few seconds and try again:

```bash
gh run list --repo jparkerweb/highwater --workflow release.yml --branch vX.Y.Z --limit 1 --json databaseId,status,url
```

Give the user the link, then run `gh run watch ID --repo jparkerweb/highwater --exit-status` in the
background, since the builds take a while.

## 7. Verify

```bash
gh release view vX.Y.Z --repo jparkerweb/highwater --json url,isDraft,assets -q '.url, .isDraft, (.assets[].name)'
```

Expect `false` and seven files: `windows-x64-setup.exe`, `windows-x64.zip`, `macos-arm64.tar.gz`, `macos-x64.tar.gz` and
`linux-x64.tar.gz`, each starting `highwater-vX.Y.Z-`, plus `SHA256SUMS.txt`
and `version.json` (what the app reads to learn about new versions, so it must be there). Give the user the link.

## If the run fails

Show the failing step with `gh run view ID --repo jparkerweb/highwater --log-failed`. Nothing is public
except the tag, and at most a draft remains.

- **A passing problem** (network, runner): `gh run rerun ID --repo jparkerweb/highwater --failed`. A
  leftover draft is replaced.
- **A problem in the code**: the tag points at a commit that can't be released. Explain the fix, then ask
  before deleting the tag (`git push origin :refs/tags/vX.Y.Z` and `git tag -d vX.Y.Z`) and tagging
  again. Never do this once the release is published: release a new patch version instead.

Never publish by hand to get around a failed build, and never move or reuse a published tag.

## Trial run

To test the builds without publishing: `gh workflow run release.yml --repo jparkerweb/highwater --ref main`.
The files stay on the run as artifacts. It builds what's on GitHub, not local changes.
