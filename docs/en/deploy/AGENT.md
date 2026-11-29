> 🌐 **English** · [Українська](../../ua/deploy/AGENT.md)

# OpenCode on the server: deployment context

This page explains how to prepare a server so that OpenCode immediately knows
your deployment IP, domain, and API base, and can tell you what to do next. It
does not change Elyra's architecture: it only adds local context and agent
instructions.

## 1. Install OpenCode on the server

Run from the checkout directory (`/opt/elyra` in the standard layout):

```sh
curl -fsSL https://opencode.ai/v2/install | bash
cd /opt/elyra
opencode
```

Connect a model provider with `/connect` in the TUI. Start OpenCode from the
repository root so `AGENTS.md` and `opencode.jsonc` are discovered automatically.

## 2. Give the agent your server IP

```sh
bash infrastructure/deployment/setup.sh --ip <SERVER_IP>
```

With HTTPS and a domain:

```sh
bash infrastructure/deployment/setup.sh --ip <SERVER_IP> \
  --domain mail.example.com --tls
```

The script:

- detects the public IP automatically when `--ip` is omitted, marking it as
  unconfirmed if only a local address was found;
- creates `infrastructure/deployment/.env.prod` on the first run with random
  secrets (`openssl rand -hex 32`, falling back to `/dev/urandom`) and mode
  `600`; later runs **never overwrite** existing secrets;
- refreshes `.deploy/host.env`, the local IP/domain/API context for the agent;
- validates the Compose configuration when Docker is available.

Secrets are never printed. `.env.prod` and `.deploy/` are ignored by Git.

## 3. What OpenCode reads

- `AGENTS.md` at the repository root — loaded automatically; project rules,
  safety, and deployment order.
- `opencode.jsonc` — adds this page to the agent instructions.
- `.deploy/host.env` — your server's actual values, read on demand.

TUI commands:

| Command | What it does |
| :--- | :--- |
| `/deploy-next` | Explains the next steps with real IP/URL values from the context. |
| `/deploy-status` | Read-only status: Git, containers, health; changes nothing. |

For example, type `/deploy-next` and the agent will give you exact commands.
Ask for `/deploy-status` to inspect the stack. To actually deploy, say so
separately — the agent asks for confirmation before destructive actions.

## 4. Keys in `.deploy/host.env`

| Variable | Purpose |
| :--- | :--- |
| `ELYRA_SERVER_IP` | Public IPv4 of the server. |
| `ELYRA_IP_CONFIRMED` | `1` when set manually or detected externally; `0` for a placeholder. |
| `ELYRA_DOMAIN` | Caddy domain (empty when TLS is off). |
| `ELYRA_TLS` | `1` when the Caddy profile is enabled. |
| `ELYRA_WEB_PORT` | Host port for the website, default `8080`. |
| `ELYRA_SITE_URL` | Public website URL. |
| `ELYRA_API_BASE` | API base for the desktop app (ends in `/api`). |
| `ELYRA_HEALTH_URL` | Health-check URL. |
| `ELYRA_DEPLOY_PATH` | Checkout path used by the deploy key / GitHub Actions. |
| `ELYRA_SSH_USER` | SSH user for the deploy key. |

The file is meant to be read by humans and agents; it contains no passwords or
tokens.

## 5. Typical first deployment

```sh
cd /opt/elyra
bash infrastructure/deployment/setup.sh --ip <SERVER_IP>
./infrastructure/deployment/deploy.sh --backup
curl -fsS "$(sed -n 's/^ELYRA_HEALTH_URL=//p' .deploy/host.env)"
```

Then follow the [production verification checklist](VERIFY.md). In the desktop
app set **Settings → Elyra Cloud → Server URL** to `ELYRA_API_BASE`.

## 6. When the IP or domain changes

Rerun the same script; it updates the context and the non-secret values in
`.env.prod`:

```sh
bash infrastructure/deployment/setup.sh --ip <NEW_IP>
bash infrastructure/deployment/setup.sh --ip <NEW_IP> --domain mail.example.com --tls
```

To go back to plain HTTP:

```sh
bash infrastructure/deployment/setup.sh --no-tls
```

## 7. Troubleshooting

| Symptom | Action |
| :--- | :--- |
| Agent does not know the IP | Check `.deploy/host.env`; if `ELYRA_IP_CONFIRMED=0`, rerun setup with `--ip`. |
| Agent uses `mail.example.com` | Point it at `.deploy/host.env` or run `/deploy-next`. |
| `.env.prod` still has `replace-with-...` | Replace the secrets, or delete the file and rerun setup. |
| Site still serves HTTP after `--tls` | Check `WEB_BIND=127.0.0.1`, the DNS A record, and `caddy` logs. |
| Context is stale | Rerun setup.sh with the current IP/domain. |

See also the [server runbook](SERVER.md), [verification checklist](VERIFY.md),
and [deployment overview](../deployment.md).
