#!/bin/sh
# Runs the no-comments rules (tools/comment-hook.py) on the lines that the
# commit adds, for edits that did not go through the Edit and Write tools:
# a shell edit, a script, a merge. The pre-commit hook calls it.
#
#   tools/comment-staged.sh
cd "$(git rev-parse --show-toplevel)" || exit 1
command -v ast-grep > /dev/null || exit 0
status=0
for file in $(git diff --cached --name-only --diff-filter=AM); do
  [ -f "$file" ] || continue
  git diff --cached -U0 -- "$file" | python3 -I -c '
import json, os, sys
print(json.dumps({"tool_input": {"file_path": os.path.abspath(sys.argv[1])},
                  "tool_response": {"patch": sys.stdin.read() or "@@ -0,0 +0,0 @@"}}))' "$file" |
    python3 -I tools/comment-hook.py || status=1
done
exit $status
