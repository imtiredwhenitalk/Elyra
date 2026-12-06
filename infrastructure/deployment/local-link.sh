#!/usr/bin/env bash
# Print the addresses another device on the same network can use to reach this
# Elyra server. Read-only: the script never starts containers or changes files.
set -Eeuo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DEPLOY_DIR="$ROOT_DIR/infrastructure/deployment"
ENV_FILE="${ELYRA_ENV_FILE:-$DEPLOY_DIR/.env.prod}"
CONTEXT_FILE="$ROOT_DIR/.deploy/host.env"

IP_OVERRIDE=""
PORT_OVERRIDE=""
JSON=0

usage() {
  cat <<'EOF'
Usage: ./infrastructure/deployment/local-link.sh [options]

Prints the LAN website, API base and health URLs for this server, so another
device can point the Elyra desktop app at Settings -> Elyra Cloud -> Server URL.

Options:
  --ip <ipv4>      Use this address instead of auto-detecting the LAN IPv4.
  --port <port>    Override the website port (default: WEB_PORT or 8080).
  --json           Print a single JSON object instead of human-readable lines.
  -h, --help       Show this help.

Environment overrides: ELYRA_ENV_FILE, ELYRA_SERVER_IP, ELYRA_WEB_PORT.
EOF
}

read_context() {
  local key="$1"
  [[ -f "$CONTEXT_FILE" ]] || return 0
  sed -n "s/^[[:space:]]*${key}[[:space:]]*=[[:space:]]*//p" "$CONTEXT_FILE" \
    | tail -n 1 \
    | sed 's/[[:space:]]*$//'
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
    [[ -n "$n" ]] || return 1
    (( 10#$n <= 255 )) || return 1
  done
  return 0
}

is_private_ipv4() {
  local ip="$1"
  [[ "$ip" == 10.* ]] && return 0
  [[ "$ip" == 192.168.* ]] && return 0
  [[ "$ip" =~ ^172\.(1[6-9]|2[0-9]|3[01])\. ]] && return 0
  return 1
}

detect_lan_ip() {
  local candidate first_private fallback
  if command -v hostname >/dev/null 2>&1; then
    for candidate in $(hostname -I 2>/dev/null || true); do
      is_ipv4 "$candidate" || continue
      [[ "$candidate" == 127.* ]] && continue
      if is_private_ipv4 "$candidate"; then
        printf '%s' "$candidate"
        return 0
      fi
      [[ -z "${fallback:-}" ]] && fallback="$candidate"
    done
  fi
  if command -v ip >/dev/null 2>&1; then
    candidate="$(ip -4 route get 1.1.1.1 2>/dev/null | awk '{for (i = 1; i <= NF; i++) if ($i == "src") { print $(i + 1); exit }}' || true)"
    if is_ipv4 "$candidate" && [[ "$candidate" != 127.* ]]; then
      printf '%s' "$candidate"
      return 0
    fi
  fi
  if [[ -n "${fallback:-}" ]]; then
    printf '%s' "$fallback"
    return 0
  fi
  return 1
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --ip)
      shift
      [[ $# -gt 0 ]] || { echo "--ip needs a value" >&2; exit 64; }
      IP_OVERRIDE="$1"
      ;;
    --port)
      shift
      [[ $# -gt 0 ]] || { echo "--port needs a value" >&2; exit 64; }
      PORT_OVERRIDE="$1"
      ;;
    --json) JSON=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 64 ;;
  esac
  shift
done

CONTEXT_IP="$(read_context ELYRA_SERVER_IP)"
CONTEXT_PORT="$(read_context ELYRA_WEB_PORT)"
CONTEXT_TLS="$(read_context ELYRA_TLS)"
CONTEXT_DOMAIN="$(read_context ELYRA_DOMAIN)"
ENV_PORT="$(read_env WEB_PORT)"
ENV_BIND="$(read_env WEB_BIND)"
ENV_TLS="$(read_env ELYRA_ENABLE_TLS)"
ENV_DOMAIN="$(read_env ELYRA_DOMAIN)"

IP="${IP_OVERRIDE:-${ELYRA_SERVER_IP:-}}"
if [[ -z "$IP" ]]; then
  IP="$(detect_lan_ip || true)"
fi
if [[ -z "$IP" ]]; then
  IP="$CONTEXT_IP"
fi
if [[ -z "$IP" ]]; then
  echo "Could not detect a LAN IPv4 address. Pass one with --ip <ipv4>." >&2
  exit 69
fi
if ! is_ipv4 "$IP"; then
  echo "Not a valid IPv4 address: $IP" >&2
  exit 64
fi

PORT="${PORT_OVERRIDE:-${ELYRA_WEB_PORT:-}}"
PORT="${PORT:-$ENV_PORT}"
PORT="${PORT:-$CONTEXT_PORT}"
PORT="${PORT:-8080}"

TLS="${ELYRA_ENABLE_TLS:-$ENV_TLS}"
TLS="${TLS:-$CONTEXT_TLS}"
DOMAIN="${ELYRA_DOMAIN:-$ENV_DOMAIN}"
DOMAIN="${DOMAIN:-$CONTEXT_DOMAIN}"
if [[ ! "$PORT" =~ ^[0-9]+$ ]]; then
  echo "Not a valid port: $PORT" >&2
  exit 64
fi

if [[ "$TLS" == "1" && -n "$DOMAIN" ]]; then
  SITE_URL="https://$DOMAIN"
  API_BASE="https://$DOMAIN/api"
  HEALTH_URL="https://$DOMAIN/api/health"
  MODE="https"
else
  SITE_URL="http://$IP:$PORT"
  API_BASE="http://$IP:$PORT/api"
  HEALTH_URL="http://$IP:$PORT/api/health"
  MODE="http"
fi

WARNING=""
if [[ "$MODE" == "http" && "$ENV_BIND" == "127.0.0.1" ]]; then
  WARNING="WEB_BIND is 127.0.0.1, so other devices cannot reach this port. Set WEB_BIND=0.0.0.0 in $ENV_FILE (or enable TLS with Caddy) before using these links."
fi

json_escape() {
  local value="$1"
  value="${value//\\/\\\\}"
  value="${value//\"/\\\"}"
  value="${value//$'\n'/\\n}"
  printf '%s' "$value"
}

if [[ "$JSON" == "1" ]]; then
  printf '{"mode":"%s","ip":"%s","port":%s,"domain":"%s","site_url":"%s","api_base":"%s","health_url":"%s","warning":"%s"}\n' \
    "$MODE" "$IP" "$PORT" "$(json_escape "$DOMAIN")" "$SITE_URL" "$API_BASE" "$HEALTH_URL" "$(json_escape "$WARNING")"
  exit 0
fi

cat <<EOF
Elyra on the local network
  Mode       : $MODE
  Server IP  : $IP
  Website    : $SITE_URL
  API base   : $API_BASE
  Health     : $HEALTH_URL

Desktop app: Settings -> Elyra Cloud -> Server URL
  $API_BASE
EOF

if [[ -n "$WARNING" ]]; then
  printf '\nWarning: %s\n' "$WARNING" >&2
fi
