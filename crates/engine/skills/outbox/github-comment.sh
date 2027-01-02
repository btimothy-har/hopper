# Posts a comment on an issue or a pull request. The line above says where.
cat > text.md
me=$(gh api user --jq .login) && since=$(date -u +%Y-%m-%dT%H:%M:%SZ) || exit 1
gh api "$comments" -F body=@text.md --jq .html_url 2> said && exit
cat said >&2
grep -q '(HTTP 4' said && exit 1

# No answer came. Look whether it is there.
sleep 2
gh api --paginate "$comments?since=$since" > there.json &&
  jq -e --arg me "$me" --rawfile text text.md 'any(.[]; .user.login == $me and (.body | rtrimstr("\n")) == ($text | rtrimstr("\n")))' there.json > /dev/null && exit
exit 75
