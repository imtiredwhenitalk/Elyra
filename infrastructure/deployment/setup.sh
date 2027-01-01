#!/usr/bin/env bash
# Prepare Elyra's production environment and the local context file used by
# OpenCode on the server. Never prints or commits secrets.
set -Eeuo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DEPLOY_DIR="$ROOT_DIR/infrastructure/deployment"
source "$DEPLOY_DIR/domain.sh"
ENV_FILE="${ELYRA_ENV_FILE:-$DEPLOY_DIR/.env.prod}"
EXAMPLE_FILE="$DEPLOY_DIR/.env.prod.example"
COMPOSE_FILE="$DEPLOY_DIR/docker-compose.prod.yml"
CONTEXT_DIR="$ROOT_DIR/.deploy"
CONTEXT_FILE="$CONTEXT_DIR/host.env"

IP="${ELYRA_SERVER_IP:-}"
DOMAIN="${ELYRA_DOMAIN:-}"
TLS="${ELYRA_ENABLE_TLS:-}"
WEB_PORT=""
DEPLOY_PATH="${ELYRA_DEPLOY_PATH:-$ROOT_DIR}"
SSH_USER="${ELYRA_SSH_USER:-${USER:-$(id -un)}}"
IP_SOURCE="none"
SET_TLS=0
if [[ -n "$TLS" ]]; then SET_TLS=1; fi
SET_DOMAIN=0
if [[ -n "$DOMAIN" ]]; then SET_DOMAIN=1; fi
SET_PORT=0
SKIP_CHECK=0

usage() {
  cat <<'EOF'
Usage: ./infrastructure/deployment/setup.sh [options]

Creates infrastructure/deployment/.env.prod on the first run (random secrets,
never printed) and always refreshes .deploy/host.env, the local IP/domain/API
context read by OpenCode. Existing .env.prod secrets are never overwritten.

Options:
  --ip <ipv4>        Server public IPv4. Skips auto-detection.
  --domain <name>    Domain for HTTPS, e.g. mail.example.com.
  --tls / --no-tls   Enable or disable the Caddy profile.
  --web-port <port>  Host port for the website, default 8080.
  --path <abs>       Checkout path stored in the agent context.
  --ssh-user <user>  SSH user stored in the agent context.
  --skip-check       Do not run `docker compose config --quiet`.
  -h, --help         Show this help.

Environment overrides: ELYRA_SERVER_IP, ELYRA_DOMAIN, ELYRA_ENABLE_TLS,
ELYRA_DEPLOY_PATH, ELYRA_SSH_USER, ELYRA_ENV_FILE.
EOF
}

read_env() {
  local key="$1"
  [[ -f "$ENV_FILE" ]] || return 0
  sed -n "s/^[[:space:]]*${key}[[:space:]]*=[[:space:]]*//p" "$ENV_FILE" \
    | tail -n 1 \
    | sed 's/[[:space:]]*$//'
}

is_ipv4() {
  local ip="$1" a b c d n
  [[ "$ip" =~ ^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$ ]] || return 1
  IFS=. read -r a b c d <<<"$ip"
  for n in "$a" "$b" "$c" "$d"; do
    (( 10#$n <= 255 )) || return 1
  done
  return 0
}

detect_ip() {
  local candidate url
  for url in https://api.ipify.org https://ifconfig.me/ip https://icanhazip.com; do
    candidate="$(curl -fsS --max-time 5 "$url" 2>/dev/null | tr -d '[:space:]' || true)"
    if is_ipv4 "$candidate"; then
      IP_SOURCE="public"
      printf '%s' "$candidate"
      return 0
    fi
  done
  if command -v hostname >/dev/null 2>&1; then
    candidate="$(hostname -I 2>/dev/null | awk '{print $1}' || true)"
    if is_ipv4 "$candidate"; then
      IP_SOURCE="local"
      printf '%s' "$candidate"
      return 0
    fi
  fi
  return 1
}

random_hex() {
  if command -v openssl >/dev/null 2>&1; then
    openssl rand -hex 32
  else
    od -An -N32 -tx1 /dev/urandom | tr -d ' \n'
  fi
}

# Update one non-secret key in an existing env file without touching secrets.
update_env_value() {
  local key="$1" value="$2" tmp
  tmp="$(mktemp "${ENV_FILE}.XXXXXX")"
  awk -v key="$key" -v value="$value" '
    $0 ~ "^[[:space:]]*" key "[[:space:]]*=" && !done {
      print key "=" value
      done=1
      next
    }
    { print }
  ' "$ENV_FILE" > "$tmp"
  if ! awk -v key="$key" '$0 ~ "^[[:space:]]*" key "[[:space:]]*=" { found=1 }
    END { exit !found }' "$tmp"; then
    printf '%s=%s\n' "$key" "$value" >> "$tmp"
  fi
  chmod 600 "$tmp"
  mv "$tmp" "$ENV_FILE"
}

ask() {
  local label="$1" default="${2:-}" answer=""
  if [[ -t 0 ]]; then
    read -r -p "$label [$default]: " answer || true
  fi
  printf '%s' "${answer:-$default}"
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --ip)
      [[ $# -ge 2 ]] || { echo "--ip requires a value" >&2; exit 64; }
      IP="$2"; IP_SOURCE="manual"; shift 2 ;;
    --domain)
      [[ $# -ge 2 ]] || { echo "--domain requires a value" >&2; exit 64; }
      DOMAIN="$2"; SET_DOMAIN=1; shift 2 ;;
    --tls) TLS=1; SET_TLS=1; shift ;;
    --no-tls) TLS=0; SET_TLS=1; shift ;;
    --web-port)
      [[ $# -ge 2 ]] || { echo "--web-port requires a value" >&2; exit 64; }
      WEB_PORT="$2"; SET_PORT=1; shift 2 ;;
    --path)
      [[ $# -ge 2 ]] || { echo "--path requires a value" >&2; exit 64; }
      DEPLOY_PATH="$2"; shift 2 ;;
    --ssh-user)
      [[ $# -ge 2 ]] || { echo "--ssh-user requires a value" >&2; exit 64; }
      SSH_USER="$2"; shift 2 ;;
    --skip-check) SKIP_CHECK=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 64 ;;
  esac
done

if [[ -n "$IP" ]] && ! is_ipv4 "$IP"; then
  echo "Not a valid IPv4 address: $IP" >&2
  exit 64
fi
# Reuse a previously confirmed IP so later flag-only reruns stay stable.
if [[ -z "$IP" && -f "$CONTEXT_FILE" ]]; then
  CONFIRMED="$(sed -n 's/^ELYRA_IP_CONFIRMED=//p' "$CONTEXT_FILE" | tail -n 1)"
  if [[ "$CONFIRMED" == "1" ]]; then
    IP="$(sed -n 's/^ELYRA_SERVER_IP=//p' "$CONTEXT_FILE" | tail -n 1)"
    if is_ipv4 "$IP"; then
      IP_SOURCE="manual"
    else
      IP=""
    fi
  fi
fi
if [[ -z "$IP" ]]; then
  IP="$(detect_ip || true)"
  if [[ -z "$IP" ]]; then
    IP="$(ask "Server IPv4 (blank = 127.0.0.1 placeholder)" "127.0.0.1")"
    IP_SOURCE="placeholder"
    if is_ipv4 "$IP" && [[ "$IP" != "127.0.0.1" ]]; then
      IP_SOURCE="manual"
    fi
  fi
fi
case "$IP_SOURCE" in
  manual|public) IP_CONFIRMED=1 ;;
  *) IP_CONFIRMED=0 ;;
esac

if [[ -z "$TLS" ]]; then
  TLS="$(read_env ELYRA_ENABLE_TLS)"
  TLS="${TLS:-0}"
fi
if [[ "$TLS" != "1" && "$TLS" != "0" ]]; then
  echo "ELYRA_ENABLE_TLS must be 0 or 1 (got: $TLS)" >&2
  exit 64
fi
if [[ -z "$DOMAIN" ]]; then
  DOMAIN="$(read_env ELYRA_DOMAIN)"
fi
if [[ "$TLS" == "1" && -z "$DOMAIN" ]]; then
  DOMAIN="$(ask "HTTPS domain (its A record must point to $IP)" "")"
  SET_DOMAIN=1
  [[ -n "$DOMAIN" ]] || { echo "--tls requires a domain (use --domain)" >&2; exit 64; }
fi
if [[ -n "$DOMAIN" ]] && ! valid_domain "$DOMAIN"; then
  echo "Invalid domain name: $DOMAIN" >&2
  exit 64
fi

if [[ -z "$WEB_PORT" ]]; then
  WEB_PORT="$(read_env WEB_PORT)"
  WEB_PORT="${WEB_PORT:-8080}"
fi
if [[ ! "$WEB_PORT" =~ ^[1-9][0-9]{0,4}$ ]] || (( WEB_PORT > 65535 )); then
  echo "Invalid web port: $WEB_PORT" >&2
  exit 64
fi

PREVIOUS_ORIGIN="https://$(read_env ELYRA_DOMAIN)"
ORIGIN=""
if [[ "$TLS" == "1" ]]; then ORIGIN="https://$DOMAIN"; fi
ENV_STATE="kept"
if [[ ! -f "$ENV_FILE" ]]; then
  [[ -f "$EXAMPLE_FILE" ]] || { echo "Missing template: $EXAMPLE_FILE" >&2; exit 66; }
  PG_PASS="$(random_hex)"
  JWT_SECRET="$(random_hex)"
  WEB_BIND="0.0.0.0"
  if [[ "$TLS" == "1" ]]; then
    WEB_BIND="127.0.0.1"
  fi

  tmp_env="$(mktemp "${ENV_FILE}.XXXXXX")"
  while IFS= read -r line || [[ -n "$line" ]]; do
    case "$line" in
      POSTGRES_PASSWORD=*) printf 'POSTGRES_PASSWORD=%s\n' "$PG_PASS" ;;
      ELYRA_JWT_SECRET=*)  printf 'ELYRA_JWT_SECRET=%s\n' "$JWT_SECRET" ;;
      ELYRA_CORS_ORIGINS=*) printf 'ELYRA_CORS_ORIGINS=%s\n' "$ORIGIN" ;;
      WEB_BIND=*)          printf 'WEB_BIND=%s\n' "$WEB_BIND" ;;
      WEB_PORT=*)          printf 'WEB_PORT=%s\n' "$WEB_PORT" ;;
      ELYRA_ENABLE_TLS=*)  printf 'ELYRA_ENABLE_TLS=%s\n' "$TLS" ;;
      ELYRA_DOMAIN=*)      printf 'ELYRA_DOMAIN=%s\n' "$DOMAIN" ;;
      *)                   printf '%s\n' "$line" ;;
    esac
  done < "$EXAMPLE_FILE" > "$tmp_env"
  chmod 600 "$tmp_env"
  mv "$tmp_env" "$ENV_FILE"
  ENV_STATE="created"

else
  # Keep existing secrets; only refresh values explicitly passed on this run.
  if [[ "$SET_TLS" == "1" ]]; then
    update_env_value ELYRA_ENABLE_TLS "$TLS"
    if [[ "$TLS" == "1" ]]; then
      update_env_value WEB_BIND 127.0.0.1
    else
      update_env_value WEB_BIND 0.0.0.0
    fi
  fi
  if [[ "$SET_DOMAIN" == "1" ]]; then
    update_env_value ELYRA_DOMAIN "$DOMAIN"
  fi
  if [[ "$SET_DOMAIN" == "1" || "$SET_TLS" == "1" ]]; then
    update_env_value ELYRA_CORS_ORIGINS "$(managed_origins "$PREVIOUS_ORIGIN" "$ORIGIN" "$(read_env ELYRA_CORS_ORIGINS)")"
  fi
  if [[ "$SET_PORT" == "1" ]]; then
    update_env_value WEB_PORT "$WEB_PORT"
  fi
  if grep -Eq 'replace-with-(a-long-random-password|a-different-long-random-password|at-least-32-random-characters)' "$ENV_FILE"; then
    echo "Warning: $ENV_FILE still contains placeholder secrets." >&2
    echo "Replace them, or remove the file and rerun setup.sh to regenerate." >&2
  fi
fi
chmod 600 "$ENV_FILE"

# Re-read values that may have just been updated in an existing env file.
WEB_PORT="$(read_env WEB_PORT)"
WEB_PORT="${WEB_PORT:-8080}"

PUBLIC_HOST="$IP"
if [[ "$TLS" == "1" ]]; then
  PUBLIC_HOST="$DOMAIN"
  SITE_URL="https://$PUBLIC_HOST"
else
  SITE_URL="http://$PUBLIC_HOST:$WEB_PORT"
fi
API_BASE="${SITE_URL}/api"

mkdir -p "$CONTEXT_DIR"
cat > "$CONTEXT_FILE" <<EOF
# Local deployment context, generated by infrastructure/deployment/setup.sh.
# Gitignored on purpose: safe to read, never commit. No secrets are stored here.
ELYRA_SERVER_IP=$IP
ELYRA_IP_CONFIRMED=$IP_CONFIRMED
ELYRA_DOMAIN=$DOMAIN
ELYRA_TLS=$TLS
ELYRA_WEB_PORT=$WEB_PORT
ELYRA_PUBLIC_HOST=$PUBLIC_HOST
ELYRA_SITE_URL=$SITE_URL
ELYRA_API_BASE=$API_BASE
ELYRA_HEALTH_URL=$API_BASE/health
ELYRA_DEPLOY_PATH=$DEPLOY_PATH
ELYRA_SSH_USER=$SSH_USER
ELYRA_CONTEXT_UPDATED=$(date -u +%Y-%m-%dT%H:%M:%SZ)
EOF
chmod 600 "$CONTEXT_FILE"

if [[ "$SKIP_CHECK" != "1" ]] && command -v docker >/dev/null 2>&1 \
  && docker compose version >/dev/null 2>&1; then
  PROFILE_ARGS=()
  if [[ "$TLS" == "1" ]]; then
    PROFILE_ARGS=(--profile tls)
  fi
  docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" \
    "${PROFILE_ARGS[@]}" config --quiet
  echo "[OK] Compose configuration is valid."
else
  echo "[..] Compose validation skipped (docker unavailable or --skip-check)."
fi

echo "[OK] Environment file $ENV_STATE: $ENV_FILE (mode 600, secrets not shown)"
echo "[OK] Agent context written: $CONTEXT_FILE (mode 600, gitignored)"
echo "     Server IP:  $IP (confirmed: $IP_CONFIRMED)"
echo "     Website:    $SITE_URL"
echo "     API base:   $API_BASE"
if [[ "$IP_CONFIRMED" != "1" ]]; then
  echo "[!!] IP is a placeholder or private guess. Rerun with --ip <public-IP>."
fi
echo "Next: ./infrastructure/deployment/deploy.sh --backup$([[ "$TLS" == "1" ]] && printf ' --tls' || true)"
echo "Then: ask OpenCode in this directory: /deploy-next"
