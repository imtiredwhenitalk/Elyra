---
description: Лише прочитати стан деплою Elyra, без змін
---
Запит статусу деплою: $ARGUMENTS

Дій лише читальні дії: нічого не запускай, не перезапускай і не перезбирай.

1. Прочитай `AGENTS.md` і `.deploy/host.env`. Якщо контексту немає або
   `ELYRA_IP_CONFIRMED != 1`, скажи про це й запропонуй
   `bash infrastructure/deployment/setup.sh --ip <IP>`.
2. Перевір стан репозиторію: `git status --short --branch` і `git log -1 --oneline`.
3. Перевір наявність і права файлів, не друкуючи вміст секретів:
   `ls -l infrastructure/deployment/.env.prod .deploy/host.env` (якщо файли є).
   Наявність заповнювачів перевір через
   `grep -q 'replace-with-' infrastructure/deployment/.env.prod` і повідом
   лише так/ні.
4. Якщо доступний Docker, покажи
   `docker compose --env-file infrastructure/deployment/.env.prod -f infrastructure/deployment/docker-compose.prod.yml [--profile tls] ps`,
   додавши `--profile tls` тільки коли `ELYRA_TLS=1`.
5. Якщо IP підтверджено, перевір health:
   `curl -fsS "$ELYRA_HEALTH_URL"`.

Підсумок українською: контекст (IP/URL), стан Git, стан контейнерів, health,
наявність секретів і один наступний крок. Ніколи не друкуй вміст `.env.prod`,
токенів або паролів.
