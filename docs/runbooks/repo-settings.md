# Repository settings

`scripts/repo-settings.sh` holds the GitHub settings of `ibrahimroshdy/vesper` as code. It reads
each setting, prints `current -> intended`, and writes only what differs, so it can run any number
of times. Every endpoint and field is from GitHub's REST description; none is guessed.

It never changes who can see the repository. Some settings exist only on a public one: while it is
private the script prints them as "needs public" and leaves them alone. Run it again once it is
public, and once more after the first docs deploy.

## Run it

Signed in to `gh` as the repository's owner (`gh auth status`):

```sh
scripts/repo-settings.sh --dry-run   # read, print, change nothing
scripts/repo-settings.sh             # apply what differs
scripts/repo-settings.sh --only merge,features
```

Needs `gh` (an account with admin on the repository; the script stops and says so otherwise) and
`jq`. Groups: `pages`, `metadata`, `features`, `merge`, `security`, `main-ruleset`, `tag-ruleset`.

## The settings

| Group | Setting | Value | Why |
|---|---|---|---|
| `pages` | Source | GitHub Actions (needs public) | `docs-pages.yml` builds and deploys the docs site, by hand |
| | The `github-pages` environment | deploys from tags `v*` too | The site describes a release, so it is deployed from its tag. GitHub makes the environment on the first deploy and allows only `main` |
| `metadata` | Description | "Wall dashboards for the home, read from across a room. One hub, many walls, edited from a phone." | Says what it is |
| | Topics | `wall-dashboard`, `kiosk`, `raspberry-pi`, `rust`, `homelab`, `low-vision`, `self-hosted` | How people find it. The script replaces the whole set: edit the list in the script, not in the web UI |
| | Homepage | the docs site's address, read from the Pages API (needs public) | |
| `features` | Issues | on | The bug and idea templates in `.github/ISSUE_TEMPLATE/` |
| | Wiki | off | The docs are `docs-site/` |
| | Projects (classic) | off | Not used |
| `merge` | Squash merge | on, the only merge method | One commit on `main` per pull request |
| | Squash commit | title from the pull request, body from its commits | A plain title becomes the commit |
| | Delete the branch on merge | on | No stale branches |
| `security` | Dependabot alerts | on | They report a known problem in a dependency; nothing opens or merges an update |
| | Secret scanning, push protection | on (needs public) | A pushed secret is refused |
| | Private vulnerability reporting | on (needs public) | The one channel [`SECURITY.md`](../../SECURITY.md) names |
| `main-ruleset` | Ruleset "main" on the default branch | no deletion, no force-push; no bypass | `main` is the release history: it must never be rewritten or removed |
| `tag-ruleset` | Ruleset "release tags" on `refs/tags/v*` | no update, no deletion; creation allowed; no bypass | A release tag is never moved or reused. CI creates each tag with `GITHUB_TOKEN` in the release job, so creation must stay open |

The merge settings govern GitHub's merge button only. Merges made locally and pushed are not
affected.

### Why `main` has no more rules

| Not set | Why |
|---|---|
| Pull requests required | A push to `main` is the release path: the maintainer pushes, CI tests, tags and releases. A pull-request rule would block that |
| Required status checks | They only apply through pull requests; CI already refuses to release when a test fails |
| Linear history | `main` carries merge commits (branches merged locally) |
| A bypass | Nobody needs to force-push or delete `main` |

To remove a broken tag (never to reuse its name), disable the "release tags" ruleset in the
repository's Settings, Rules, Rulesets, delete the tag, and enable it again. The script puts it
back as written on its next run.

## Sources

- REST description: `github/rest-api-description`, `descriptions/api.github.com/api.github.com.json`
  (read 2026-11-12, version 1.1.4).
- Rulesets on private repositories need GitHub Pro, Team or Enterprise Cloud: GitHub docs,
  `data/reusables/gated-features/repo-rules.md`.

## Verify

After applying, the dry run is the check: every line says `(ok)` and "0 setting(s) would change".
