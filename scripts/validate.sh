#!/usr/bin/env bash
# Runs the 11-step validation workflow against a running API using curl + jq.
# Usage: scripts/validate.sh [base_url]   (default http://localhost:8080)
# Resets dev data first so the run always creates exactly 5 tasks.
set -euo pipefail

API="${1:-${API_BASE_URL:-http://localhost:8080}}"
ADMIN_EMAIL=admin@example.com ADMIN_PASSWORD='AdminPass123!'
BOND_EMAIL=jamesbond@example.com BOND_PASSWORD='BondPass007!'

bold=$'\e[1m' green=$'\e[32m' red=$'\e[31m' dim=$'\e[2m' reset=$'\e[0m'
step() { printf '\n%s▸ %s%s\n' "$bold" "$*" "$reset"; }
ok()   { printf '  %s✓%s %s\n' "$green" "$reset" "$*"; }
fail() { printf '  %s✗ %s%s\n' "$red" "$*" "$reset"; exit 1; }

# call METHOD PATH [TOKEN] [JSON] -> sets $status and $body
call() {
  local method=$1 path=$2 token=${3:-} data=${4:-}
  local args=(-sS -X "$method" -w '\n%{http_code}')
  [[ -n $token ]] && args+=(-H "Authorization: Bearer $token")
  [[ -n $data ]] && args+=(-H 'Content-Type: application/json' -d "$data")
  local out; out=$(curl "${args[@]}" "$API$path")
  status=${out##*$'\n'}; body=${out%$'\n'*}
}
expect() { [[ $status == "$1" ]] || fail "expected HTTP $1, got $status: $body"; }

login() { # email password -> prints JWT
  local email=$1 password=$2 challenge code
  call POST /auth/login "" "$(jq -nc --arg e "$email" --arg p "$password" '{email:$e,password:$p}')"; expect 200
  jq -e 'has("access_token") | not' <<<"$body" >/dev/null || fail "login returned a JWT before 2FA"
  challenge=$(jq -r .login_challenge_id <<<"$body")
  ok "login_challenge_id=$challenge (no JWT yet)" >&2
  call GET "/dev/email-logs/latest?email=$email"; expect 200
  code=$(jq -r .code <<<"$body"); ok "code from dev email log: $code" >&2
  call POST /auth/verify-2fa "" "$(jq -nc --arg c "$challenge" --arg k "$code" '{login_challenge_id:$c,code:$k}')"; expect 200
  ok "2FA verified, role=$(jq -r .user.role <<<"$body")" >&2
  jq -r .access_token <<<"$body"
}

step "0. Reset dev data"
call POST /dev/reset; expect 200; ok "tasks, challenges, emails cleared"

step "1. Create Admin and James Bond"
call POST /seed/users; expect 200
ok "$(jq -r '[.users[] | "\(.full_name) <\(.email)> \(.role)"] | join(", ")' <<<"$body")"

step "2-4. Admin login + 2FA"
ADMIN_TOKEN=$(login "$ADMIN_EMAIL" "$ADMIN_PASSWORD")

step "5. Admin creates exactly 5 tasks"
ids=()
for spec in "Recover the stolen Lektor decryptor|high" "Surveil Le Chiffre at Casino Royale|medium" \
            "File expense report for the Aston Martin|low" "Brief Q on the new gadgets|medium" "Renew licence to kill|low"; do
  call POST /tasks "$ADMIN_TOKEN" "$(jq -nc --arg t "${spec%|*}" --arg p "${spec#*|}" '{title:$t,priority:$p}')"; expect 201
  ids+=("$(jq -r .id <<<"$body")"); ok "created: ${spec%|*} (${spec#*|})"
done

step "6. Assign exactly 3 tasks to James Bond"
call POST /tasks/assign "$ADMIN_TOKEN" "$(jq -nc --arg a "${ids[0]}" --arg b "${ids[1]}" --arg c "${ids[2]}" \
  --arg e "$BOND_EMAIL" '{task_ids:[$a,$b,$c],assignee_email:$e}')"; expect 200
ok "assigned $(jq '.tasks | length' <<<"$body") tasks to $(jq -r .assignee.email <<<"$body")"

step "7-8. James Bond login + 2FA"
BOND_TOKEN=$(login "$BOND_EMAIL" "$BOND_PASSWORD")

step "9. James Bond tries to create a task"
call POST /tasks "$BOND_TOKEN" '{"title":"Go rogue","priority":"high"}'; expect 403
ok "403 Forbidden: $(jq -r .error.message <<<"$body")"

step "10. GET /tasks/view-my-tasks as James Bond"
call GET /tasks/view-my-tasks "$BOND_TOKEN"; expect 200
[[ $(jq .summary.total_assigned_tasks <<<"$body") == 3 ]] || fail "expected 3 tasks"
[[ $(jq .cache.hit <<<"$body") == false ]] || fail "expected cache.hit=false on first call"
ok "3 tasks, cache.hit=false"

step "11. Call it again"
call GET /tasks/view-my-tasks "$BOND_TOKEN"; expect 200
[[ $(jq .cache.hit <<<"$body") == true ]] || fail "expected cache.hit=true on second call"
ok "cache.hit=true"
printf '\n%sFinal response:%s\n' "$dim" "$reset"
jq . <<<"$body"
printf '\n%sJames Bond token (paste into the frontend or Swagger):%s\n%s\n' "$dim" "$reset" "$BOND_TOKEN"
