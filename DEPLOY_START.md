# Деплой: стартова картка / Deployment quick card

> 🌐 [English](#english) · [Українська](#українська)

## Українська

Завтра на сервері: нижче мінімум команд. Повна інструкція —
[`docs/ua/deploy/SERVER.md`](docs/ua/deploy/SERVER.md), довідка для OpenCode —
[`docs/ua/deploy/AGENT.md`](docs/ua/deploy/AGENT.md).

```sh
# 1. Клон (якщо ще немає) і вхід у каталог
sudo mkdir -p /opt/elyra && sudo chown "$USER":"$USER" /opt/elyra
git clone https://github.com/imtiredwhenitalk/Elyra.git /opt/elyra
cd /opt/elyra

# 2. Автоконфігурація: IP сервера задаєш сам
bash infrastructure/deployment/setup.sh --ip <SERVER_IP>
# з HTTPS: ... --ip <SERVER_IP> --domain mail.example.com --tls

# 3. Перевірка й деплой (додай --tls, якщо увімкнув HTTPS)
./infrastructure/deployment/deploy.sh --check
./infrastructure/deployment/deploy.sh --backup

# 4. Health (адресу візьме з .deploy/host.env)
curl -fsS "$(sed -n 's/^ELYRA_HEALTH_URL=//p' .deploy/host.env)"
```

Потім відкрийте OpenCode у `/opt/elyra` і напишіть `/deploy-next` — агент
прочитає `.deploy/host.env` і підкаже наступні кроки з вашим IP. Для перевірки
стану без змін — `/deploy-status`.

**Важливо:** `.env.prod` і `.deploy/` не комітити. Секрети генеруються локально
і не виводяться на екран.

## English

Tomorrow on the server: the minimum set of commands. Full walkthrough:
[`docs/en/deploy/SERVER.md`](docs/en/deploy/SERVER.md); agent reference:
[`docs/en/deploy/AGENT.md`](docs/en/deploy/AGENT.md).

```sh
# 1. Clone (if needed) and enter the checkout
sudo mkdir -p /opt/elyra && sudo chown "$USER":"$USER" /opt/elyra
git clone https://github.com/imtiredwhenitalk/Elyra.git /opt/elyra
cd /opt/elyra

# 2. Autoconfigure with your server IP
bash infrastructure/deployment/setup.sh --ip <SERVER_IP>
# with HTTPS: ... --ip <SERVER_IP> --domain mail.example.com --tls

# 3. Validate and deploy (add --tls if HTTPS is enabled)
./infrastructure/deployment/deploy.sh --check
./infrastructure/deployment/deploy.sh --backup

# 4. Health (URL comes from .deploy/host.env)
curl -fsS "$(sed -n 's/^ELYRA_HEALTH_URL=//p' .deploy/host.env)"
```

Then start OpenCode in `/opt/elyra` and type `/deploy-next`. The agent reads
`.deploy/host.env` and suggests the next steps with your real IP. Use
`/deploy-status` for a read-only check.

**Important:** never commit `.env.prod` or `.deploy/`. Secrets are generated
locally and never printed.
