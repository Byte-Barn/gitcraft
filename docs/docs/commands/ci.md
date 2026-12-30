---
title: CI templates
---

# CI templates

Ready-made CI jobs for Python projects, for **GitHub Actions** and **GitLab CI**.

```bash
gitcraft list ci                  # what is available
gitcraft preview ci ruff          # read one before adding it
gitcraft add ci ruff pytest       # add by short name
gitcraft add ci lint              # add a whole group
gitcraft add ci lint --dry-run    # see what would change
```

## Which platform

gitcraft reads your `origin` remote, then looks for `.gitlab-ci.yml`, `.gitlab/` or
`.github/`. Pass `--platform github` or `--platform gitlab` to choose yourself.

| | GitHub | GitLab |
|---|---|---|
| Files go to | `.github/workflows/` | `.gitlab/ci/` |
| Turned on by | being there | an `include:` line in `.gitlab-ci.yml`, added for you |

Files you have edited are not overwritten unless you pass `--force`.
Your existing `.gitlab-ci.yml` content is kept.

`GITCRAFT_TEMPLATES_URL` points gitcraft at another copy of the `templates/` folder,
such as your team's fork.

## Issue and merge request templates

`add issue-template` and `add pr-template` (alias `mr`) detect the platform the same way.

| | GitHub | GitLab |
|---|---|---|
| Issue templates | `.github/ISSUE_TEMPLATE/*.yml` | `.gitlab/issue_templates/*.md` |
| Pull / merge request templates | `.github/PULL_REQUEST_TEMPLATE/` | `.gitlab/merge_request_templates/` |

## Dry run and undo

Add `--dry-run` to any `add` to see what would change. `gitcraft undo` takes back the last
`add` in the repository. A file you have edited since is left as it is.

## GitHub rate limit

`gitignore` and `license` lists come from GitHub's API, which allows 60 anonymous requests
an hour. Set `GITHUB_TOKEN` to raise the limit.
