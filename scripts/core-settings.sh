#!/usr/bin/env bash
# The settings that let core (the public repository the train publishes to) run the gate, set
# once by the operator at a terminal; the train never runs this.
#
#   scripts/core-settings.sh [--dry] [--queue shadow|off [--timeout <minutes>]] [<owner>/<repo>]
#                                               (default: the remote `core` of this checkout)
#
# Idempotent. Only an administrator may move master, else a gate
# branch's workflow could move master and run its own code beside the cache token, and
# CACHIX_AUTH_TOKEN goes on stdin, so it is in no argument, file or printed line.
#
# `--dry` reads core and prints each write instead of sending it, and reads no secret.
# `--queue shadow` turns on core's merge queue, its ruleset printed by `scripts/train.sh live
# --ruleset`: groups of three to five, and the status `live` that `train live` posts not
# required, so nothing the queue merges waits for the box. It requires no review, which core's one
# login could not give its own pull requests; the box runs only heads the maintainer admitted
# there (`scripts/train.sh admit`). Its status check timeout is the least above the live half
# plus one poll unless `--timeout` names more, and a timeout below that is refused. `--queue off`
# deletes that ruleset. Without `--queue`, the queue's ruleset is left as it is.
#
# Needs `gh` logged in as an administrator of core, and secretspec holding CACHIX_AUTH_TOKEN.
set -euo pipefail

# The workflows that run in core; app/cli/tests/guards/gate_yml.rs holds the list to their own
# `on:` and `if:`.
core_workflows=(gate.yml gate-passes.yml gate-store.yml publication.yml)

die() {
  printf 'core-settings: %s\n' "$*" >&2
  exit 1
}
usage() { die "usage: scripts/core-settings.sh [--dry] [--queue shadow|off [--timeout <minutes>]] [<owner>/<repo>]"; }
dry=0 queue="" timeout=()
while (($#)); do
  case "$1" in
    --dry) dry=1 ;;
    --queue) [[ "${2:-}" == shadow || "${2:-}" == off ]] || usage; queue="$2"; shift ;;
    --timeout) [[ "${2:-}" =~ ^[1-9][0-9]*$ ]] || usage; timeout=(--timeout "$2"); shift ;;
    -*) usage ;;
    *) break ;;
  esac
  shift
done
(($# <= 1)) || usage
[[ -z "${timeout[*]}" || "$queue" == shadow ]] || usage
((dry)) || [[ -t 0 ]] || die "the operator runs this at a terminal, once; it is never run by a script."
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Under --dry, a call is sent only when it reads (`reads`): `repo view`, `secret list`, or an `api`
# call with no field, no body and no method but GET, since `gh api` with a field POSTs. Every other
# call is printed with the body it would send. app/script-guards' core_settings.rs holds the rule.
reads() {
  local arg method=GET
  case "${1:-} ${2:-}" in
    "repo view" | "secret list") return 0 ;;
    "api "*) shift ;;
    *) return 1 ;;
  esac
  while (($#)); do
    arg="$1"
    shift
    case "$arg" in
      -f | -F | --field | --raw-field | --input | -f?* | -F?* | --field=* | --raw-field=* | --input=*) return 1 ;;
      -X | --method) method="${1:-}" && shift ;;
      -X?*) method="${arg#-X}" ;;
      --method=*) method="${arg#--method=}" ;;
    esac
  done
  [[ "$method" == GET ]]
}
gh() {
  if ((dry)) && ! reads "$@"; then
    printf 'core-settings: would run: gh'
    printf ' %q' "$@"
    printf '\n'
    [[ " $* " != *" --input - "* ]] || sed 's/^/core-settings:     /'
    return 0
  fi
  command gh "$@"
}

if (($#)); then
  repo="$1"
else
  url="$(git config --get remote.core.url)" || die "this checkout has no remote \`core\`; name the repository: scripts/core-settings.sh <owner>/<repo>"
  [[ "$url" =~ github\.com[:/]([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)$ ]] || die "core ($url) is not a GitHub repository"
  repo="${BASH_REMATCH[1]%.git}"
fi
[[ "$repo" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || die "\"$repo\" is not <owner>/<repo>"
[[ "$(gh repo view "$repo" --json visibility -q .visibility)" == PUBLIC ]] \
  || die "$repo is not public, so its runners are not free: nothing set"
# Asked before any write, so a timeout the tool refuses sets nothing.
if [[ "$queue" == shadow ]]; then
  queue_ruleset="$(scripts/train.sh live --ruleset "${timeout[@]}")" \
    || die "the queue's ruleset was refused (above): nothing set"
fi

echo "core-settings: Actions on in $repo, GitHub's actions and the two Nix actions alone"
gh api --silent -X PUT "repos/$repo/actions/permissions" -F enabled=true -f allowed_actions=selected
gh api --silent -X PUT "repos/$repo/actions/permissions/selected-actions" \
  -F github_owned_allowed=true -F verified_allowed=false \
  -f 'patterns_allowed[]=cachix/install-nix-action@*' \
  -f 'patterns_allowed[]=nix-community/cache-nix-action/restore@*' \
  -f 'patterns_allowed[]=nix-community/cache-nix-action/save@*'

echo "core-settings: the runs' token reads only"
gh api --silent -X PUT "repos/$repo/actions/permissions/workflow" \
  -f default_workflow_permissions=read -F can_approve_pull_request_reviews=false

echo "core-settings: an outside contributor's run waits for an approval"
gh api --silent -X PUT "repos/$repo/actions/permissions/fork-pr-contributor-approval" \
  -f approval_policy=all_external_contributors

echo "core-settings: ${core_workflows[*]} on, every other workflow off"
while IFS=$'\t' read -r id path state; do
  if [[ " ${core_workflows[*]} " == *" ${path#.github/workflows/} "* ]]; then
    [[ "$state" != active ]] || continue
    gh api --silent -X PUT "repos/$repo/actions/workflows/$id/enable"
    echo "core-settings:   $path on"
  else
    [[ "$state" == active ]] || continue
    gh api --silent -X PUT "repos/$repo/actions/workflows/$id/disable"
    echo "core-settings:   $path off"
  fi
done < <(gh api --paginate "repos/$repo/actions/workflows" --jq '.workflows[] | "\(.id)\t\(.path)\t\(.state)"')

# The train's publish pushes as the owner, an administrator; a run's token never is one. Core's
# fast-forward ruleset is left as it is.
update_rules="master-updates-admin-only"
echo "core-settings: the ruleset $update_rules, under which only an administrator may move master"
ruleset="$(cat <<JSON
{"name": "$update_rules", "target": "branch", "enforcement": "active",
 "conditions": {"ref_name": {"include": ["refs/heads/master"], "exclude": []}},
 "rules": [{"type": "update"}],
 "bypass_actors": [{"actor_type": "RepositoryRole", "actor_id": 5, "bypass_mode": "always"}]}
JSON
)"
id="$(gh api "repos/$repo/rulesets" --jq ".[] | select(.name == \"$update_rules\") | .id")"
if [[ -n "$id" ]]; then
  gh api --silent -X PUT "repos/$repo/rulesets/$id" --input - <<<"$ruleset"
else
  gh api --silent -X POST "repos/$repo/rulesets" --input - <<<"$ruleset"
fi

# An environment secret, not a repository one: a gate branch runs its own commit's workflows,
# which could name any repository secret.
echo "core-settings: the environment cachix, which a run on master alone enters"
gh api --silent -X PUT "repos/$repo/environments/cachix" --input - <<'JSON'
{"deployment_branch_policy": {"protected_branches": false, "custom_branch_policies": true}}
JSON
master=""
while IFS=$'\t' read -r id type name; do
  if [[ "$type" == branch && "$name" == master ]]; then
    master="$id"
  else
    gh api --silent -X DELETE "repos/$repo/environments/cachix/deployment-branch-policies/$id"
    echo "core-settings:   the $type $name may no longer enter it"
  fi
done < <(gh api "repos/$repo/environments/cachix/deployment-branch-policies" \
  --jq '.branch_policies[] | "\(.id)\t\(.type // "branch")\t\(.name)"')
[[ -n "$master" ]] ||
  gh api --silent -X POST "repos/$repo/environments/cachix/deployment-branch-policies" -f name=master -f type=branch

echo "core-settings: the secret CACHIX_AUTH_TOKEN, from secretspec, in the environment cachix"
if ((dry)); then
  echo "core-settings: would set it from secretspec, on stdin (--dry reads no secret)"
else
  token="$(secretspec get CACHIX_AUTH_TOKEN --file secretspec.toml --reason "core-settings: the publication's Cachix push token")" \
    || die "secretspec has no CACHIX_AUTH_TOKEN: secretspec set CACHIX_AUTH_TOKEN, then run this again"
  [[ -n "$token" ]] || die "secretspec's CACHIX_AUTH_TOKEN is empty: nothing set"
  printf '%s' "$token" | gh secret set CACHIX_AUTH_TOKEN --env cachix --repo "$repo"
fi
if gh secret list --app actions --repo "$repo" --json name --jq '.[].name' | grep -qx CACHIX_AUTH_TOKEN; then
  gh secret delete CACHIX_AUTH_TOKEN --app actions --repo "$repo"
  echo "core-settings:   the repository's own copy deleted"
fi

# The name is app/tooling's `settings::RULESET`.
queue_rules="master-merge-queue"
id="$(gh api "repos/$repo/rulesets" --jq ".[] | select(.name == \"$queue_rules\") | .id")"
case "$queue" in
  shadow)
    echo "core-settings: the ruleset $queue_rules: the merge queue on, the status live not required"
    if [[ -n "$id" ]]; then
      gh api --silent -X PUT "repos/$repo/rulesets/$id" --input - <<<"$queue_ruleset"
    else
      gh api --silent -X POST "repos/$repo/rulesets" --input - <<<"$queue_ruleset"
    fi
    ;;
  off)
    echo "core-settings: the ruleset $queue_rules deleted: the merge queue off"
    [[ -z "$id" ]] || gh api --silent -X DELETE "repos/$repo/rulesets/$id"
    ;;
  "") ;;
esac
echo "core-settings: done"
