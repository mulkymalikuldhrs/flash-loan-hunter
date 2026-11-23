#!/usr/bin/env bash
# scripts/push_flh.sh - publikasi Flash Loan Hunter ke 5 remote:
#   flh-gitlab       https://gitlab.com/mulkymalikuldhr/flash-loan-hunter.git
#   flh-gh-uldaher   https://github.com/mulkymalikuldhaher/flash-loan-hunter.git
#   flh-gh-org       https://github.com/dhaher-labs/flash-loan-hunter.git
#   flh-codeberg     https://codeberg.org/mulkymalikuldhr/flash-loan-hunter.git
#   flh-codeberg-org https://codeberg.org/Dhaher-Labs/flash-loan-hunter.git
#
# Otorisasi owner 2026-11-23 (GitLab + GitHub user/org + Codeberg user/org).
# Keamanan token: token dibaca runtime dari file creds ke variabel memori SAJA;
# tidak pernah di-echo/di-log; semua output difilter scrub(); tanpa force-push;
# .git/config tetap menyimpan URL bersih tanpa token.
#
# Penggunaan:
#   bash scripts/push_flh.sh all      # create (bila perlu) + push main & tag + verify
#   bash scripts/push_flh.sh verify   # ls-remote anonim saja (tanpa kredensial)
#
# Prasyarat: FLH_CREDS mengarah ke file creds (default /home/z/my-project/upload/creds.txt):
#   baris 32 = GitLab PAT (glpat, 62 char dgn titik), baris 42 = Codeberg token,
#   baris 7 = GitHub classic (user mulkymalikuldhaher, akses org dhaher-labs),
#   baris 20 = GitHub fine-grained (mulkymalikuldhaher), baris 26 = GitHub fine-grained (org Dhaher Labs).
set -uo pipefail

REPO_DIR="$(cd "$(dirname "$0")/.." && pwd)"
CREDS="${FLH_CREDS:-/home/z/my-project/upload/creds.txt}"
BRANCH="main"
TAG="v0.1.0"
DESC="Flash Loan Hunter v0.1.0 - multi-chain (EVM+Solana) flash-loan candidate scanner: discover, simulate, fail-closed. Rust skeleton 19 crates, 0 external deps. Blueprint v0.4. Status: skeleton, NOT live."
TOPICS_JSON='{"names":["defi","flash-loan","arbitrage","mev","rust","solana","evm","simulation","risk-management","audit"]}'
TOPICS_CB='{"topics":["defi","flash-loan","arbitrage","mev","rust","solana","evm","simulation","risk-management","audit"]}'
fail=0

[ -r "$CREDS" ] || { echo "FATAL: creds file tidak terbaca: $CREDS"; exit 1; }

# ---- token extraction (memori saja) ----
trim() { tr -d '\r\n \t'; }
GL_T="$(awk 'NR==32' "$CREDS" | trim)"   # GitLab PAT
CB_T="$(awk 'NR==42' "$CREDS" | trim)"   # Codeberg token
GH7="$(awk 'NR==7'  "$CREDS" | trim)"    # GitHub classic (user mulkymalikuldhaher, org dhaher-labs)
GH20="$(awk 'NR==20' "$CREDS" | trim)"   # GitHub fine-grained mulkymalikuldhaher
GH26="$(awk 'NR==26' "$CREDS" | trim)"   # GitHub fine-grained org Dhaher Labs

for v in GL_T CB_T GH7 GH20 GH26; do
  [ -n "${!v}" ] || { echo "FATAL: token kosong ($v) - baris creds bergeser?"; exit 1; }
done

# ---- scrub: hapus jejak token dari SEMUA output ----
scrub() { sed -e "s|${GL_T}|[REDACTED-GL]|g" -e "s|${CB_T}|[REDACTED-CB]|g" \
             -e "s|${GH7}|[REDACTED-GH]|g"  -e "s|${GH20}|[REDACTED-GH]|g" \
             -e "s|${GH26}|[REDACTED-GH]|g" \
             -e "s#\(x-access-token\|oauth2\|git\):[^@]*@#[REDACTED]@#g"; }

# ---- whoami: identifikasi token, cetak login SAJA ----
gh_login() { curl -s --max-time 20 -H "Authorization: Bearer $1" -H "Accept: application/vnd.github+json" https://api.github.com/user | python3 -c 'import json,sys; print(json.load(sys.stdin).get("login","?"))' 2>/dev/null; }
gl_login() { curl -s --max-time 20 -H "PRIVATE-TOKEN: $GL_T" https://gitlab.com/api/v4/user | python3 -c 'import json,sys; print(json.load(sys.stdin).get("username","?"))' 2>/dev/null; }
cb_login() { curl -s --max-time 20 -H "Authorization: token $CB_T" https://codeberg.org/api/v1/user | python3 -c 'import json,sys; print(json.load(sys.stdin).get("login","?"))' 2>/dev/null; }

# ---- helper API: cetak hanya HTTP status (body disimpan sementara di /tmp) ----
code_of() { curl -s --max-time 30 -o /tmp/flh_api.json -w '%{http_code}' "$@"; }
json_field() { python3 -c "import json,sys; d=json.load(open('/tmp/flh_api.json')); print(d.get(sys.argv[1],''))" "$1" 2>/dev/null; }

# ============ 1) GITLAB ============
gitlab_setup() {
  echo "== GitLab mulkymalikuldhr/flash-loan-hunter =="
  local who code id
  who="$(gl_login)"; echo "  login: $who"
  code=$(code_of -H "PRIVATE-TOKEN: $GL_T" "https://gitlab.com/api/v4/projects/mulkymalikuldhr%2Fflash-loan-hunter")
  if [ "$code" = "200" ]; then echo "  repo: EXISTS"
  else
    echo "  probe: HTTP $code -> CREATE"
    code=$(code_of -H "PRIVATE-TOKEN: $GL_T" "https://gitlab.com/api/v4/projects" \
      --data-urlencode "name=flash-loan-hunter" \
      --data-urlencode "description=$DESC" \
      --data "visibility=public&default_branch=main")
    echo "  create result: HTTP $code"
    if [ "$code" != "201" ]; then echo "  GitLab CREATE FAIL"; fail=1; return 1; fi
  fi
  id="$(json_field id)"
  code=$(code_of -X PUT -H "PRIVATE-TOKEN: $GL_T" "https://gitlab.com/api/v4/projects/$id" \
    --data-urlencode "description=$DESC" \
    --data "topics=defi,flash-loan,arbitrage,mev,rust,solana,evm,simulation,risk-management,audit")
  echo "  desc+topics: HTTP $code"
}

# ============ 2) GITHUB (user + org) ============
GH_UL_T="$GH20"      # token push repo personal (dipilih ulang runtime)
GH_ORG_T="$GH7"      # token push repo org (fallback classic)

github_setup() {
  local code login20 login7
  login20="$(gh_login "$GH20")"; login7="$(gh_login "$GH7")"
  echo "GitHub token map: GH7=$login7 GH20=$login20"
  [ "$login20" = "mulkymalikuldhaher" ] && GH_UL_T="$GH20" || GH_UL_T="$GH7"

  echo "== GitHub mulkymalikuldhaher/flash-loan-hunter =="
  code=$(code_of -H "Authorization: Bearer $GH_UL_T" "https://api.github.com/repos/mulkymalikuldhaher/flash-loan-hunter")
  if [ "$code" = "200" ]; then echo "  repo: EXISTS"
  else
    echo "  probe: HTTP $code -> CREATE"
    code=$(code_of -H "Authorization: Bearer $GH_UL_T" -H "Accept: application/vnd.github+json" \
      -d "{\"name\":\"flash-loan-hunter\",\"description\":\"$DESC\",\"private\":false,\"auto_init\":false}" \
      "https://api.github.com/user/repos")
    echo "  create result: HTTP $code"
    if [ "$code" != "201" ]; then echo "  GitHub personal CREATE FAIL"; fail=1; return 1; fi
  fi
  code=$(code_of -X PUT -H "Authorization: Bearer $GH_UL_T" -H "Accept: application/vnd.github+json" \
    -d "$TOPICS_JSON" "https://api.github.com/repos/mulkymalikuldhaher/flash-loan-hunter/topics")
  echo "  topics: HTTP $code"

  echo "== GitHub org dhaher-labs/flash-loan-hunter =="
  code=$(code_of -H "Authorization: Bearer $GH26" "https://api.github.com/repos/dhaher-labs/flash-loan-hunter")
  if [ "$code" = "200" ]; then
    echo "  repo: EXISTS"
    GH_ORG_T="$GH26"
  else
    echo "  probe: HTTP $code -> CREATE (fine-grained org token)"
    code=$(code_of -H "Authorization: Bearer $GH26" -H "Accept: application/vnd.github+json" \
      -d "{\"name\":\"flash-loan-hunter\",\"description\":\"$DESC\",\"private\":false,\"auto_init\":false}" \
      "https://api.github.com/orgs/dhaher-labs/repos")
    echo "  create result: HTTP $code"
    if [ "$code" = "201" ]; then
      GH_ORG_T="$GH26"
    else
      echo "  fallback: classic token"
      code=$(code_of -H "Authorization: Bearer $GH7" -H "Accept: application/vnd.github+json" \
        -d "{\"name\":\"flash-loan-hunter\",\"description\":\"$DESC\",\"private\":false,\"auto_init\":false}" \
        "https://api.github.com/orgs/dhaher-labs/repos")
      echo "  create fallback: HTTP $code"
      if [ "$code" = "201" ]; then GH_ORG_T="$GH7"; else echo "  GitHub org CREATE FAIL"; fail=1; return 1; fi
    fi
  fi
  code=$(code_of -X PUT -H "Authorization: Bearer $GH_ORG_T" -H "Accept: application/vnd.github+json" \
    -d "$TOPICS_JSON" "https://api.github.com/repos/dhaher-labs/flash-loan-hunter/topics")
  echo "  topics: HTTP $code"
}

# ============ 3) CODEBERG (user + org) ============
codeberg_setup() {
  echo "== Codeberg mulkymalikuldhr/flash-loan-hunter =="
  local code who
  who="$(cb_login)"; echo "  login: $who"
  code=$(code_of -H "Authorization: token $CB_T" "https://codeberg.org/api/v1/repos/mulkymalikuldhr/flash-loan-hunter")
  if [ "$code" = "200" ]; then echo "  repo: EXISTS"
  else
    echo "  probe: HTTP $code -> CREATE"
    code=$(code_of -H "Authorization: token $CB_T" -H "Content-Type: application/json" \
      -d "{\"name\":\"flash-loan-hunter\",\"description\":\"$DESC\",\"private\":false,\"auto_init\":false,\"default_branch\":\"main\"}" \
      "https://codeberg.org/api/v1/user/repos")
    echo "  create result: HTTP $code"
    if [ "$code" != "201" ]; then echo "  Codeberg personal CREATE FAIL"; fail=1; return 1; fi
  fi
  code=$(code_of -X PUT -H "Authorization: token $CB_T" -H "Content-Type: application/json" \
    -d "$TOPICS_CB" "https://codeberg.org/api/v1/repos/mulkymalikuldhr/flash-loan-hunter/topics")
  echo "  topics: HTTP $code"

  echo "== Codeberg org Dhaher-Labs/flash-loan-hunter =="
  code=$(code_of -H "Authorization: token $CB_T" "https://codeberg.org/api/v1/repos/Dhaher-Labs/flash-loan-hunter")
  if [ "$code" = "200" ]; then echo "  repo: EXISTS"
  else
    echo "  probe: HTTP $code -> CREATE"
    code=$(code_of -H "Authorization: token $CB_T" -H "Content-Type: application/json" \
      -d "{\"name\":\"flash-loan-hunter\",\"description\":\"$DESC\",\"private\":false,\"auto_init\":false,\"default_branch\":\"main\"}" \
      "https://codeberg.org/api/v1/orgs/Dhaher-Labs/repos")
    echo "  create result: HTTP $code"
    if [ "$code" != "201" ]; then echo "  Codeberg org CREATE FAIL"; fail=1; return 1; fi
  fi
  code=$(code_of -X PUT -H "Authorization: token $CB_T" -H "Content-Type: application/json" \
    -d "$TOPICS_CB" "https://codeberg.org/api/v1/repos/Dhaher-Labs/flash-loan-hunter/topics")
  echo "  topics: HTTP $code"
}

# ============ 4) PUSH ============
push_one() {
  local name="$1" url="$2" rc i
  echo "-- push $name ($BRANCH + $TAG) --"
  for i in 1 2 3 4; do
    GIT_TERMINAL_PROMPT=0 GIT_ASKPASS=/bin/true \
      timeout 240 git -C "$REPO_DIR" push "$url" "$BRANCH" "$TAG" > /tmp/flh_push.log 2>&1
    rc=$?
    if [ "$rc" = "0" ]; then
      echo "   PUSH OK rc=0 (attempt $i)"
      return 0
    fi
    scrub < /tmp/flh_push.log | tail -2
    [ $i -lt 4 ] && sleep 40
  done
  echo "   PUSH FAIL rc=$rc (4 attempt)"
  fail=1
  return 1
}

push_all() {
  push_one "flh-gitlab"       "https://oauth2:${GL_T}@gitlab.com/mulkymalikuldhr/flash-loan-hunter.git"
  push_one "flh-gh-uldaher"   "https://x-access-token:${GH_UL_T}@github.com/mulkymalikuldhaher/flash-loan-hunter.git"
  push_one "flh-gh-org"       "https://x-access-token:${GH_ORG_T}@github.com/dhaher-labs/flash-loan-hunter.git"
  push_one "flh-codeberg"     "https://mulkymalikuldhr:${CB_T}@codeberg.org/mulkymalikuldhr/flash-loan-hunter.git"
  push_one "flh-codeberg-org" "https://mulkymalikuldhr:${CB_T}@codeberg.org/Dhaher-Labs/flash-loan-hunter.git"
}

# ============ 5) VERIFY (ls-remote anonim, publik) ============
verify_one() {
  local name="$1" url="$2" out
  out="$(GIT_TERMINAL_PROMPT=0 timeout 60 git ls-remote "$url" "refs/heads/$BRANCH" "refs/tags/$TAG" 2>&1 \
    | awk '{print substr($1,1,8), $2}' | paste -sd' | ' -)"
  if [ -n "$out" ]; then echo "  VERIFY OK $name: $out"; else echo "  VERIFY FAIL $name (kosong/unreachable)"; fail=1; fi
}

verify_all() {
  verify_one "flh-gitlab"       "https://gitlab.com/mulkymalikuldhr/flash-loan-hunter.git"
  verify_one "flh-gh-uldaher"   "https://github.com/mulkymalikuldhaher/flash-loan-hunter.git"
  verify_one "flh-gh-org"       "https://github.com/dhaher-labs/flash-loan-hunter.git"
  verify_one "flh-codeberg"     "https://codeberg.org/mulkymalikuldhr/flash-loan-hunter.git"
  verify_one "flh-codeberg-org" "https://codeberg.org/Dhaher-Labs/flash-loan-hunter.git"
}

# ============ main ============
case "${1:-}" in
  all)
    gitlab_setup
    github_setup
    codeberg_setup
    push_all
    echo "---- ls-remote anonim ----"
    verify_all
    echo "RESULT: $([ $fail = 0 ] && echo ALL-OK || echo PARTIAL-FAIL)"
    exit $fail
    ;;
  verify)
    verify_all
    exit $fail
    ;;
  *)
    echo "Penggunaan: bash scripts/push_flh.sh all|verify"
    exit 2
    ;;
esac
