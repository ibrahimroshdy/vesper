#!/usr/bin/env bash
# Vesper's GitHub repository settings, as code.
#
# Idempotent: it reads every setting first and writes only what differs. The runbook
# (docs/runbooks/repo-settings.md) says what each setting is for.
#
# Usage: scripts/repo-settings.sh [--dry-run] [--repo OWNER/NAME] [--only LIST]
#   --dry-run          read everything, print current -> intended, change nothing
#   --repo OWNER/NAME  default: ibrahimroshdy/vesper
#   --only LIST        comma-separated groups; default: all of them
#
# Groups: pages, metadata, features, merge, security, main-ruleset, tag-ruleset.
#
# Visibility: Pages, secret scanning, push protection and private vulnerability reporting need a
# public repository on a personal account. While it is private the script reports them as "needs
# public" and leaves them alone; run it again once it is public.
#
# Needs gh, signed in as an account with admin on the repository, and jq:
#   scripts/repo-settings.sh --dry-run
#
# Every endpoint and field is from GitHub's REST description (github/rest-api-description,
# descriptions/api.github.com, read 2026-11-12):
#   GET, PATCH /repos/{owner}/{repo}            description, homepage, has_issues, has_wiki,
#                                               has_projects, allow_squash_merge,
#                                               allow_merge_commit, allow_rebase_merge,
#                                               squash_merge_commit_title (PR_TITLE),
#                                               squash_merge_commit_message (COMMIT_MESSAGES),
#                                               delete_branch_on_merge
#   PUT /repos/{owner}/{repo}/topics            { names: [...] }, replaces the whole set
#   GET, POST /repos/{owner}/{repo}/rulesets    name, target (branch | tag), enforcement (active),
#   GET, PUT /repos/{owner}/{repo}/rulesets/{ruleset_id}
#                                               bypass_actors, conditions.ref_name.include and
#                                               exclude (~DEFAULT_BRANCH), rules: deletion,
#                                               non_fast_forward, update (update_allows_fetch_and_merge)
#   GET, POST, PUT /repos/{owner}/{repo}/pages  build_type (workflow), html_url
#   GET, POST /repos/{owner}/{repo}/environments/github-pages/deployment-branch-policies
#                                               name, type (tag)
#   GET, PUT /repos/{owner}/{repo}/vulnerability-alerts                 Dependabot alerts
#   GET, PUT /repos/{owner}/{repo}/private-vulnerability-reporting      enabled
#   PATCH /repos/{owner}/{repo}                 security_and_analysis: secret_scanning,
#                                               secret_scanning_push_protection
# Rulesets on a private repository need GitHub Pro, Team or Enterprise Cloud (GitHub docs,
# data/reusables/gated-features/repo-rules.md); this account is Pro.
set -euo pipefail

dry=
repo=ibrahimroshdy/vesper
only=

usage() { sed -n '9,14p' "$0" | sed 's/^# \{0,1\}//'; }
while (($#)); do
  case $1 in
    --dry-run) dry=1 ;;
    --repo) repo=${2:?--repo needs OWNER/NAME}; shift ;;
    --only) only=${2:?--only needs a list}; shift ;;
    -h | --help) usage; exit 0 ;;
    *) echo "unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
  shift
done

die() { echo "repo-settings: $*" >&2; exit 1; }
command -v gh >/dev/null || die "gh is not installed"
command -v jq >/dev/null || die "jq is not installed"

# ---- reads ---------------------------------------------------------------------------------------
repo_json=$(gh api "repos/$repo") || die "cannot read $repo; is gh signed in as an account that can see it? (gh auth status)"
[[ $(jq -r '.permissions.admin' <<<"$repo_json") == true ]] ||
  die "the active gh account ($(gh api user -q .login)) is not an admin of $repo"
visibility=$(jq -r '.visibility' <<<"$repo_json")
private=$(jq -r '.private' <<<"$repo_json")
# The HTTP status of a GET, for endpoints that answer 204 or 404 rather than a body.
http_status() { { gh api -i "$1" 2>/dev/null || true; } | head -1 | awk '{print $2}'; }

# ---- output --------------------------------------------------------------------------------------
changes=0
deferred=0
section() { printf '\n== %s\n' "$1"; }
# show NAME CURRENT INTENDED [public]; "public" marks a setting that waits for a public repository.
show() {
  local name=$1 cur=$2 want=$3 state=${4:-}
  if [[ $state == public ]]; then
    printf '  %-30s %s -> %s   (needs public)\n' "$name" "$cur" "$want"
    deferred=$((deferred + 1))
  elif [[ $cur == "$want" ]]; then
    printf '  %-30s %s   (ok)\n' "$name" "$cur"
  else
    printf '  %-30s %s -> %s\n' "$name" "$cur" "$want"
    changes=$((changes + 1))
  fi
}
# apply DESCRIPTION -- COMMAND...; prints what it would do on a dry run.
apply() {
  local desc=$1; shift; [[ $1 == -- ]] && shift
  if [[ -n $dry ]]; then printf '  would: %s\n' "$desc"; else printf '  apply: %s\n' "$desc"; "$@" >/dev/null; fi
}
api_json() { local method=$1 path=$2 body=$3; gh api -X "$method" "$path" --input - <<<"$body"; }

# ---- which groups ------------------------------------------------------------------------------
all_groups=(pages metadata features merge security main-ruleset tag-ruleset)
if [[ -n $only ]]; then
  IFS=, read -r -a groups <<<"$only"
  for g in "${groups[@]}"; do [[ " ${all_groups[*]} " == *" $g "* ]] || die "unknown group: $g"; done
else
  groups=("${all_groups[@]}")
fi
want() { [[ " ${groups[*]} " == *" $1 "* ]]; }

echo "repository: $repo ($visibility)$([[ -n $dry ]] && echo '   DRY RUN: nothing is changed')"

# ---- pages (before metadata: the homepage is the Pages URL) ----------------------------------------
# docs-pages.yml builds and deploys the site, by hand, from a release tag. GitHub makes the
# github-pages environment on the first deploy and lets only main use it, so a v* tag policy is
# added then: run this again after a first deploy that was refused.
pages_json=
[[ $(http_status "repos/$repo/pages") == 200 ]] && pages_json=$(gh api "repos/$repo/pages")
if want pages; then
  section "pages (source: GitHub Actions)"
  cur=$([[ -n $pages_json ]] && jq -r '.build_type // "?"' <<<"$pages_json" || echo "not set up")
  if [[ $private == true ]]; then
    show "pages source" "$cur" workflow public
  else
    show "pages source" "$cur" workflow
    if [[ -z $pages_json ]]; then
      apply "create the Pages site, source GitHub Actions" -- api_json POST "repos/$repo/pages" '{"build_type":"workflow"}'
      [[ -n $dry ]] || pages_json=$(gh api "repos/$repo/pages")
    elif [[ $cur != workflow ]]; then
      apply "set the Pages source to GitHub Actions" -- api_json PUT "repos/$repo/pages" '{"build_type":"workflow"}'
    fi
    env_path="repos/$repo/environments/github-pages/deployment-branch-policies"
    if [[ $(http_status "$env_path") == 200 ]]; then
      cur=$(gh api "$env_path" --jq '[.branch_policies[] | select(.type == "tag" and .name == "v*")] | length')
      show "pages deploys from tags v*" "$([[ $cur -gt 0 ]] && echo yes || echo no)" yes
      [[ $cur -gt 0 ]] || apply "let the github-pages environment deploy from tags v*" -- \
        api_json POST "$env_path" '{"name":"v*","type":"tag"}'
    else
      printf '  %-30s %s\n' "pages deploys from tags v*" "(no github-pages environment yet: run again after the first deploy)"
    fi
  fi
fi

# ---- metadata ------------------------------------------------------------------------------------
description="Self-hosted dashboard for any screen: a TV, a tablet, a picture frame or a Raspberry Pi. Clock, weather, calendars, photos and homelab status. Docker image, MCP server and CLI. Built in Rust."
topics=(self-hosted dashboard homelab docker raspberry-pi rust mcp mcp-server kiosk digital-signage smart-display calendar weather photo-frame)
if want metadata; then
  section "metadata"
  c=$(jq -r '.description // "(none)"' <<<"$repo_json")
  show description "$c" "$description"
  [[ $c == "$description" ]] ||
    apply "set the description" -- api_json PATCH "repos/$repo" "$(jq -n --arg d "$description" '{description: $d}')"
  c=$(jq -r '.homepage // "" | if . == "" then "(none)" else . end' <<<"$repo_json")
  # The homepage is the docs site's own address, read from the Pages API once it exists.
  if [[ -n $pages_json ]]; then
    w=$(jq -r '.html_url | sub("^http://"; "https://")' <<<"$pages_json")
    show homepage "$c" "$w"
    [[ $c == "$w" ]] || apply "set the homepage to the docs site" -- \
      api_json PATCH "repos/$repo" "$(jq -n --arg h "$w" '{homepage: $h}')"
  else
    show homepage "$c" "(the docs site)" public
  fi
  c=$(jq -r '.topics | sort | join(",")' <<<"$repo_json"); [[ -n $c ]] || c="(none)"
  w=$(printf '%s\n' "${topics[@]}" | sort | paste -sd, -)
  show topics "$c" "$w"
  [[ $c == "$w" ]] || apply "replace the topics" -- \
    api_json PUT "repos/$repo/topics" "$(printf '%s\n' "${topics[@]}" | jq -R . | jq -s '{names: .}')"
fi

# ---- features ------------------------------------------------------------------------------------
# Issues on (the templates in .github/ISSUE_TEMPLATE); the wiki and classic projects off: the
# docs live in docs-site/ and on the hub.
if want features; then
  section "features"
  feat_want='{"has_issues": true, "has_wiki": false, "has_projects": false}'
  diff=0
  for k in has_issues has_wiki has_projects; do
    c=$(jq -r --arg k "$k" '.[$k]' <<<"$repo_json"); w=$(jq -r --arg k "$k" '.[$k]' <<<"$feat_want")
    show "$k" "$c" "$w"; [[ $c == "$w" ]] || diff=1
  done
  ((diff)) && apply "PATCH repos/$repo (issues, wiki, projects)" -- api_json PATCH "repos/$repo" "$feat_want"
fi

# ---- merge ---------------------------------------------------------------------------------------
# For pull requests only: squash, the pull request's title as the commit title, its branch's
# commits as the body, the branch deleted after. Merge commits made locally and pushed to main
# (the release path) are not affected: these settings govern GitHub's merge button.
merge_want='{
  "allow_squash_merge": true, "allow_merge_commit": false, "allow_rebase_merge": false,
  "squash_merge_commit_title": "PR_TITLE", "squash_merge_commit_message": "COMMIT_MESSAGES",
  "delete_branch_on_merge": true
}'
if want merge; then
  section "merge"
  diff=0
  for k in $(jq -r 'keys_unsorted[]' <<<"$merge_want"); do
    c=$(jq -r --arg k "$k" '.[$k]' <<<"$repo_json"); w=$(jq -r --arg k "$k" '.[$k]' <<<"$merge_want")
    show "$k" "$c" "$w"; [[ $c == "$w" ]] || diff=1
  done
  ((diff)) && apply "PATCH repos/$repo (merge settings)" -- api_json PATCH "repos/$repo" "$merge_want"
fi

# ---- security ------------------------------------------------------------------------------------
# Dependabot alerts only report; nothing here opens or merges an update. SECURITY.md's one channel
# is private vulnerability reporting.
if want security; then
  section "security"
  c=$([[ $(http_status "repos/$repo/vulnerability-alerts") == 204 ]] && echo on || echo off)
  show "dependabot alerts" "$c" on
  [[ $c == on ]] || apply "enable Dependabot alerts" -- gh api -X PUT "repos/$repo/vulnerability-alerts"
  ss=$(jq -r '.security_and_analysis.secret_scanning.status // "unavailable"' <<<"$repo_json")
  pp=$(jq -r '.security_and_analysis.secret_scanning_push_protection.status // "unavailable"' <<<"$repo_json")
  c=$(gh api "repos/$repo/private-vulnerability-reporting" -q 'if .enabled then "on" else "off" end' 2>/dev/null) || c=unavailable
  if [[ $private == true ]]; then
    show "secret scanning" "$ss" enabled public
    show "push protection" "$pp" enabled public
    show "private vulnerability reports" "$c" on public
  else
    show "secret scanning" "$ss" enabled
    show "push protection" "$pp" enabled
    [[ $ss == enabled && $pp == enabled ]] || apply "enable secret scanning and push protection" -- \
      api_json PATCH "repos/$repo" '{"security_and_analysis":{"secret_scanning":{"status":"enabled"},"secret_scanning_push_protection":{"status":"enabled"}}}'
    show "private vulnerability reports" "$c" on
    [[ $c == on ]] || apply "enable private vulnerability reporting" -- gh api -X PUT "repos/$repo/private-vulnerability-reporting"
  fi
fi

# ---- rulesets ------------------------------------------------------------------------------------
existing_rulesets=$(gh api "repos/$repo/rulesets")
# The differences between a live ruleset and the intended one, one line each (empty when equal).
# Only the parameters the intended rule names are compared; GitHub adds defaults of its own. A
# boolean parameter that is false comes back absent (Kept saw it 2026-10-07 on the same update
# rule), so an absent parameter equals an intended false.
ruleset_diff() {
  jq -rn --argjson cur "$1" --argjson want "$2" '
    def norm: if type == "array" then (map(norm) | sort_by(tostring)) elif type == "object" then with_entries(.value |= norm) else . end;
    ($cur.rules | map({key: .type, value: (.parameters // {})}) | from_entries) as $c
    | ($want.rules | map(.type)) as $wt
    | [ (if $cur.enforcement != $want.enforcement then "enforcement \($cur.enforcement) -> \($want.enforcement)" else empty end),
        (if ($cur.conditions | norm) != ($want.conditions | norm) then "conditions \($cur.conditions | tojson) -> \($want.conditions | tojson)" else empty end),
        (if ([$cur.bypass_actors[]? | {actor_id, actor_type, bypass_mode}] | norm) != ($want.bypass_actors | norm)
          then "bypass \([$cur.bypass_actors[]? | {actor_id, actor_type, bypass_mode}] | tojson) -> \($want.bypass_actors | tojson)" else empty end),
        ($want.rules[] | . as $r
          | if ($c | has($r.type) | not) then "add rule \($r.type)"
            else ($r.parameters // {} | to_entries[]
              | select((.value | norm) != ($c[$r.type][.key] | norm))
              | select((.value == false and $c[$r.type][.key] == null) | not)
              | "rule \($r.type).\(.key): \($c[$r.type][.key] | tojson) -> \(.value | tojson)")
            end),
        ($cur.rules[] | select(.type as $t | $wt | index($t) | not) | "remove rule \(.type)")
      ] | .[]'
}
# upsert_ruleset LABEL BODY
upsert_ruleset() {
  local label=$1 body=$2 name id cur d
  name=$(jq -r .name <<<"$body")
  id=$(jq -r --arg n "$name" '.[] | select(.name == $n) | .id' <<<"$existing_rulesets" | head -1)
  if [[ -z $id ]]; then
    show "$label" "(none)" "ruleset \"$name\""
    printf '  intended: %s\n' "$(jq -c . <<<"$body")"
    apply "create ruleset \"$name\"" -- api_json POST "repos/$repo/rulesets" "$body"
    return
  fi
  cur=$(gh api "repos/$repo/rulesets/$id")
  d=$(ruleset_diff "$cur" "$body")
  if [[ -z $d ]]; then
    show "$label" "ruleset \"$name\" (id $id)" "ruleset \"$name\" (id $id)"
  else
    show "$label" "ruleset \"$name\" (id $id)" "updated"
    sed 's/^/    /' <<<"$d"
    apply "update ruleset \"$name\" (id $id)" -- api_json PUT "repos/$repo/rulesets/$id" "$body"
  fi
}

# main: no deletion, no force-push. That is all, on purpose:
# - no pull-request rule and no required checks: a push to main is the release path (CI tests,
#   tags and releases it), and main moves by direct pushes from the maintainer's machine;
# - no required linear history: main carries merge commits (feature branches merged locally);
# - no bypass: nobody needs to force-push or delete main.
if want main-ruleset; then
  section "main ruleset (the default branch: no deletion, no force-push)"
  body=$(jq -n '{
    name: "main", target: "branch", enforcement: "active", bypass_actors: [],
    conditions: {ref_name: {include: ["~DEFAULT_BRANCH"], exclude: []}},
    rules: [{type: "deletion"}, {type: "non_fast_forward"}]}')
  upsert_ruleset "main ruleset" "$body"
fi

# Release tags: a v* tag is never moved or deleted (a tag is never reused; Flux elects the
# newest). Creating one stays allowed: the release job mints each tag with GITHUB_TOKEN
# (`gh release create vX.Y.Z --target <sha>`). No bypass; an admin who must remove a broken tag
# disables the ruleset in Settings first, on purpose.
if want tag-ruleset; then
  section "tag ruleset (release tags v*: never moved or deleted)"
  body=$(jq -n '{
    name: "release tags", target: "tag", enforcement: "active", bypass_actors: [],
    conditions: {ref_name: {include: ["refs/tags/v*"], exclude: []}},
    rules: [{type: "update", parameters: {update_allows_fetch_and_merge: false}}, {type: "deletion"}]}')
  upsert_ruleset "tag ruleset" "$body"
fi

# ---- summary -------------------------------------------------------------------------------------
echo
if [[ -n $dry ]]; then
  echo "dry run: $changes setting(s) would change."
else
  echo "applied $changes change(s)."
fi
((deferred == 0)) || echo "$deferred setting(s) wait for a public repository: run this again then."
