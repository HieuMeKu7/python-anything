#!/bin/sh
set -eu

list=${1:-.github/upstreams.json}
write=${UPSTREAM_WRITE:-0}

entries=$(jq -c '.[]' "$list")
printf '%s\n' "$entries" | while IFS= read -r entry; do
  [ -n "$entry" ] || continue
  repo=$(printf '%s' "$entry" | jq -r .repo)
  seen=$(printf '%s' "$entry" | jq -r .commit)
  ported=$(printf '%s' "$entry" | jq -r .ported)
  head=$(gh api "repos/$repo/commits/HEAD" --jq .sha)
  if [ "$head" = "$seen" ]; then
    echo "$repo: no commits after $seen"
    continue
  fi
  body=$(mktemp)
  {
    gh api "repos/$repo/compare/$seen...$head" >"$body.json"
    total=$(jq .total_commits "$body.json")
    echo "[$repo](https://github.com/$repo) has $total commits after \`$seen\`, the commit python-anything read for $ported."
    echo
    jq -r --argjson shown "${UPSTREAM_SHOWN:-60}" '
      def title: .commit.message | split("\n")[0];
      def kind: title | (capture("^(?<k>[a-z]+)(\\([^)]*\\))?!?:") // {k: "other"}).k;
      [.commits[] | select(kind | IN("refactor", "test", "chore", "docs", "ci", "style", "build") | not)] as $main
      | (if ($main | length) > 0 then "Features, fixes and other changes, newest last:\n" else empty end),
        ($main[:$shown][] | "- [`\(.sha[0:8])`](\(.html_url)) \(title | gsub("@"; "@​") | gsub("#"; "#​"))"),
        (if ($main | length) > $shown then "- and \(($main | length) - $shown) more" else empty end),
        ([.commits[] | kind | select(IN("refactor", "test", "chore", "docs", "ci", "style", "build"))]
          | group_by(.) | map("\(length) \(.[0])") | if length > 0 then "\nAlso: " + join(", ") + "." else empty end)
    ' "$body.json"
    if [ "$total" -gt "$(jq '.commits | length' "$body.json")" ]; then
      echo
      echo "GitHub lists only the first $(jq '.commits | length' "$body.json") of them here."
    fi
    rm -f "$body.json"
    echo
    echo "Every change: https://github.com/$repo/compare/$seen...$head"
    echo
    echo "Read them and bring over what applies, then set \`commit\` for $repo in \`.github/upstreams.json\` to \`$head\` and close this issue."
  } >"$body"
  cat "$body"
  if [ "$write" = 1 ]; then
    title="Upstream changed: $repo"
    open=$(gh issue list --repo "$GITHUB_REPOSITORY" --state open --search "\"$title\" in:title" \
      --json number,title --jq "map(select(.title == \"$title\")) | .[0].number // empty")
    if [ -n "$open" ]; then
      gh issue edit "$open" --repo "$GITHUB_REPOSITORY" --body-file "$body"
    else
      gh issue create --repo "$GITHUB_REPOSITORY" --title "$title" --body-file "$body"
    fi
  fi
  rm -f "$body"
done
