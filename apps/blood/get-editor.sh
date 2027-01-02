#!/bin/sh
# Gets Penpal's editor at one fixed version, into penpal-editor/. The editor has a repository of its own:
# https://github.com/mmichelli/penpal-editor. The version is the one line `rev=` below. build.sh and web/build.sh run this.
# A newer editor: write its version here, then scripts/blood.sh test.
#   PENPAL_EDITOR=/a/clone   uses a clone that is already here. Without it, a clone beside Erle's repository is used
#                            when there is one (beside the first folder of it, where this is a worktree), and else it is fetched.
set -e
cd "$(dirname "$0")"
rev=c9e67cbe87162cb42fb03cb71ca8190495a5abfa
[ "$(cat penpal-editor/.rev 2>/dev/null)" != "$rev" ] || exit 0
from=${PENPAL_EDITOR:-}
if [ -z "$from" ]; then
  first=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true)
  for beside in ../../../penpal-editor "${first:+$first/../../penpal-editor}"; do
    [ -n "$from" ] || [ -z "$beside" ] || [ ! -d "$beside/.git" ] || from=$beside
  done
fi
if [ -z "$from" ]; then
  from=penpal-editor.git
  [ -d "$from" ] || git clone -q --bare https://github.com/mmichelli/penpal-editor "$from"
  git -C "$from" cat-file -e "$rev^{commit}" 2>/dev/null || git -C "$from" fetch -q origin '+refs/heads/*:refs/heads/*'
fi
git -C "$from" cat-file -e "$rev^{commit}" 2>/dev/null || { echo "get-editor.sh: $from has no version $rev" >&2; exit 1; }
rm -rf penpal-editor && mkdir penpal-editor
git -C "$from" archive "$rev" > penpal-editor/all.tar
tar xf penpal-editor/all.tar -C penpal-editor
rm penpal-editor/all.tar
echo "$rev" > penpal-editor/.rev
echo "penpal-editor/ is the editor at $rev"
