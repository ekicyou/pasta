#!/usr/bin/env bash
# クラウドのセッションで PR を作り、CI の結果を読み、squash マージする（gh の REST だけを使う）。
#
# クラウドでは GraphQL が断られ、gh pr / gh run / gh repo が使えない。決まりは .kiro/steering/cloud.md にある。
#
#   cloud-pr.sh needs-ci <base>                        CI を待つ PR か（0 = 待つ・1 = 待たない）
#   cloud-pr.sh open <base> <title> <body-file>        PR を作る（開いた PR があれば使う）。「<番号> <URL>」を出す
#   cloud-pr.sh checks <番号>                          CI の結果（0 = 緑・1 = 赤・2 = 実行中）
#   cloud-pr.sh merge <番号> <subject> <body-file>     squash マージし、main のコミットを出す
#
# どのコマンドも、呼び方の誤りと API の失敗は 3 で終わる。
set -uo pipefail

REPO='repos/{owner}/{repo}'

die() { echo "cloud-pr: $*" >&2; exit 3; }
api() { gh api "$@" || die "gh api failed: $1 $2"; }

branch() {
  local b
  b=$(git branch --show-current)
  [ -n "$b" ] || die "detached HEAD"
  echo "$b"
}

pushed_head() {
  local remote
  remote=$(api "$REPO/pulls/$1" --jq .head.sha) || exit 3
  [ "$remote" = "$(git rev-parse HEAD)" ] || die "PR head $remote is not the local HEAD; push first"
  echo "$remote"
}

cmd_needs_ci() {
  [ $# -eq 1 ] || die "usage: needs-ci <base>"
  local files
  files=$(git diff --name-only --no-renames "origin/$1...HEAD") || die "cannot diff against origin/$1"
  grep -E '^(crates|editors|\.github|\.cargo)/|^(Cargo\.(toml|lock)|deny\.toml|about.*)$' <<<"$files"
}

cmd_open() {
  [ $# -eq 3 ] && [ -f "$3" ] || die "usage: open <base> <title> <body-file>"
  local head owner found
  head=$(branch) || exit 3
  [ "$head" != "$1" ] || die "the current branch is the base branch"
  owner=$(api "$REPO" --jq .owner.login) || exit 3
  found=$(api -X GET "$REPO/pulls" -f state=open -f base="$1" -f head="$owner:$head" --jq '.[0] // empty | "\(.number) \(.html_url)"') || exit 3
  if [ -n "$found" ]; then echo "$found"; return; fi
  api -X POST "$REPO/pulls" -f title="$2" -f head="$head" -f base="$1" -F body=@"$3" --jq '"\(.number) \(.html_url)"'
}

cmd_checks() {
  [ $# -eq 1 ] || die "usage: checks <number>"
  local sha runs id
  sha=$(pushed_head "$1") || exit 3
  runs=$(api -X GET "$REPO/actions/runs" -f head_sha="$sha" -f event=pull_request -f per_page=100 \
    --jq '.workflow_runs[] | [.id, .status, .conclusion // "-", .name] | @tsv') || exit 3
  [ -n "$runs" ] || { echo "pending: no workflow run yet for $sha"; return 2; }
  echo "$runs"
  if awk -F'\t' '$2 != "completed" { found = 1 } END { exit !found }' <<<"$runs"; then
    echo pending
    return 2
  fi
  if awk -F'\t' '$3 !~ /^(success|skipped|neutral)$/ { found = 1 } END { exit !found }' <<<"$runs"; then
    for id in $(awk -F'\t' '$3 !~ /^(success|skipped|neutral)$/ { print $1 }' <<<"$runs"); do
      api -X GET "$REPO/actions/runs/$id/jobs" -f per_page=100 \
        --jq '.jobs[] | select(.conclusion != "success" and .conclusion != "skipped") | "red: \(.name) (job \(.id)) \(.html_url)"' || exit 3
    done
    return 1
  fi
  echo green
}

cmd_merge() {
  [ $# -eq 3 ] && [ -f "$3" ] || die "usage: merge <number> <subject> <body-file>"
  local sha
  sha=$(pushed_head "$1") || exit 3
  api -X PUT "$REPO/pulls/$1/merge" -f merge_method=squash -f sha="$sha" \
    -f commit_title="$2 (#$1)" -F commit_message=@"$3" --jq '"merged \(.sha)"'
}

[ $# -ge 1 ] || die "usage: needs-ci | open | checks | merge"
cmd=$1
shift
case "$cmd" in
  needs-ci) cmd_needs_ci "$@" ;;
  open) cmd_open "$@" ;;
  checks) cmd_checks "$@" ;;
  merge) cmd_merge "$@" ;;
  *) die "unknown command: $cmd" ;;
esac
