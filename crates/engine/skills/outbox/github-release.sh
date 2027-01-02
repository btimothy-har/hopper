# Publishes the release of a tag that is already on GitHub, with these notes. The line above says which.
cat > notes.md
gh release create "$tag" --repo "$repo" --title "${title:-$tag}" --verify-tag --notes-file notes.md && exit

# It may be there all the same, when no answer came.
sleep 2
if gh release view "$tag" --repo "$repo" --json body --jq .body > there.md 2> said; then
  [ "$(tr -d '\r' < there.md)" = "$(cat notes.md)" ] && exit
  echo "There is a release of $tag already, with other notes." >&2
  exit 1
fi
cat said >&2
grep -q 'release not found' said && exit 1
exit 75
