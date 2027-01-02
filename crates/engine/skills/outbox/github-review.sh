# Sends a review of a pull request, answers to review comments, or both. The line above says where.
cat > new.json
# Without remarks it is the plain text.
jq -e .remarks new.json > /dev/null 2>&1 ||
  { jq -Rs '{text: ., remarks: []}' new.json > plain.json && mv plain.json new.json; } || exit 1
drop() { gh api -X DELETE "$pull/reviews/$1" > /dev/null; }

# A draft that an earlier try left is deleted. One with any other words is yours, and stays.
gh api --paginate "$pull/reviews" --jq '.[] | select(.state == "PENDING") | {id, body}' > old.json || exit 1
if [ -s old.json ]; then
  old=$(jq .id old.json)
  gh api "$pull/reviews/$old/comments?per_page=100" > words.json || exit 1
  jq -en --slurpfile old old.json --slurpfile words words.json --slurpfile new new.json \
    '[$old[0].body, $words[0][].body] - ["", $new[0].text, $new[0].remarks[].text] == []' > /dev/null ||
    { echo "You have begun a review there yourself. Submit or discard it first." >&2; exit 1; }
  drop "$old" || exit 1
fi

# Nobody else sees a draft.
jq 'def side: if .side == "before" then "LEFT" else "RIGHT" end;
  {commit_id: .commit, body: .text, comments: [.remarks[] | select(.answers | not)
    | {path, side: side, line: .last, body: .text}
    + if .first < .last then {start_side: side, start_line: .first} else {} end]} | del(.[] | nulls)' new.json > draft.json &&
  gh api "$pull/reviews" --input draft.json > made.json || { cat made.json >&2; exit 1; }
id=$(jq .id made.json)
jq -c --slurpfile made made.json '.remarks[] | select(.answers) | {variables: {draft: $made[0].node_id, to: .answers, text},
  query: "mutation($draft: ID!, $to: ID!, $text: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewId: $draft, pullRequestReviewThreadId: $to, body: $text}) { clientMutationId } }"}' new.json |
  while read -r answer; do printf %s "$answer" | gh api graphql --input - > /dev/null || exit 1; done ||
  { drop "$id"; exit 1; }

# This publishes all of it. When no answer comes, the draft itself tells whether it went out.
gh api "$pull/reviews/$id/events" -f event="${event:-COMMENT}" --jq .html_url && exit
sleep 2
case $(gh api "$pull/reviews/$id" --jq .state) in
  PENDING) drop "$id" && exit 1 ;;
  COMMENTED | CHANGES_REQUESTED | APPROVED) exit 0 ;;
esac
exit 75
