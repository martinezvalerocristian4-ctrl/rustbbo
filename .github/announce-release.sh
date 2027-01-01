#!/usr/bin/env bash
set -euo pipefail

tag="$1"
notes="$2"
english="changelog/${tag#v}.en.md"

if [ -z "${DISCORD_WEBHOOK:-}" ]; then
  echo "::warning::the secret DISCORD_RELEASES_WEBHOOK is missing: Discord was not told about $tag"
  exit 0
fi
if [ -f "$english" ]; then
  notes="$english"
fi

jq -n --rawfile notes "$notes" --arg tag "$tag" --arg role "$DISCORD_ROLE" \
  --arg url "https://github.com/$GITHUB_REPOSITORY/releases/tag/$tag" '
  def shortened: if length <= 4000 then . else (.[0:3900] | sub("\n[^\n]*$"; "")) + "\n\n[Read the rest](\($url))" end;
  {
    content: "<@&\($role)> Rustbbo \($tag) is out. [Download it](<\($url)>), or update from the client.",
    allowed_mentions: {roles: [$role]},
    embeds: [{
      title: "Rustbbo \($tag)",
      url: $url,
      color: 14960947,
      description: ($notes | gsub("\r"; "") | sub("^## English\n+"; "") | sub("\\s+$"; "") | shortened)
    }]
  }' |
  curl -sS --fail-with-body --retry 3 -H 'Content-Type: application/json' --data-binary @- "$DISCORD_WEBHOOK?wait=true" > /dev/null
