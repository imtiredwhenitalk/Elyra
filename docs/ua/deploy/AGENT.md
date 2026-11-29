> 🌐 [English](../../en/deploy/AGENT.md) · **Українська**

# OpenCode на сервері: контекст деплою

Ця сторінка пояснює, як підготувати сервер так, щоб OpenCode одразу знав IP,
домен і API-адресу вашого розгортання та міг сказати, що робити далі. Вона не
змінює архітектуру Elyra: додається лише локальний контекст і інструкції для
агента.

## 1. Встановіть OpenCode на сервері

Виконайте в каталозі checkout (`/opt/elyra` за типовою схемою):

```sh
curl -fsSL https://opencode.ai/v2/install | bash
cd /opt/elyra
opencode
```

У TUI через `/connect` підключіть провайдера моделі. Запускайте OpenCode саме з
кореня репозиторію: тоді автоматично завантажаться `AGENTS.md` і
`opencode.jsonc`, а значить агент побачить правила проєкту й цю сторінку.

## 2. Дайте агенту IP сервера

```sh
bash infrastructure/deployment/setup.sh --ip <SERVER_IP>
```

З HTTPS і доменом:

```sh
bash infrastructure/deployment/setup.sh --ip <SERVER_IP> \
  --domain mail.example.com --tls
```

Скрипт:

- визначає публічний IP автоматично, якщо `--ip` не вказано (і позначає його
  як непідтверджений, якщо вдалося отримати лише локальну адресу);
- першого запуску створює `infrastructure/deployment/.env.prod` із випадковими
  секретами (`openssl rand -hex 32`, fallback — `/dev/urandom`) і режимом `600`;
  подальші запуски **не перезаписують** наявні секрети;
- оновлює локальний файл `.deploy/host.env` — контекст IP/домен/API для агента;
- перевіряє Compose (`deploy.sh --check` еквівалент), якщо доступний Docker.

Секрети ніколи не виводяться на екран. `.env.prod` і `.deploy/` ігноруються Git.

## 3. Що читає OpenCode

- `AGENTS.md` у корені — автоматично; правила проєкту, безпека, порядок деплою.
- `opencode.jsonc` — додає цю сторінку до інструкцій агента.
- `.deploy/host.env` — фактичні значення вашого сервера (агент читає за потреби).

Команди в TUI:

| Команда | Що робить |
| :--- | :--- |
| `/deploy-next` | Пояснює наступні кроки з реальними IP/URL із контексту. |
| `/deploy-status` | Лише читає стан: Git, контейнери, health; нічого не змінює. |

Напишіть, наприклад: «/deploy-next» — і агент підкаже точні команди. Щоб він
перевірив стан: «/deploy-status». Щоб запустити деплой, скажіть це окремо —
агент запитає підтвердження перед деструктивними діями.

## 4. Ключі файлу контексту `.deploy/host.env`

| Змінна | Призначення |
| :--- | :--- |
| `ELYRA_SERVER_IP` | Публічний IPv4 сервера. |
| `ELYRA_IP_CONFIRMED` | `1` — IP задано вручну або знайдено зовнішнім сервісом; `0` — заглушка. |
| `ELYRA_DOMAIN` | Домен для Caddy (порожній, якщо TLS вимкнено). |
| `ELYRA_TLS` | `1` — профіль Caddy увімкнено. |
| `ELYRA_WEB_PORT` | Порт сайту на хості, типово `8080`. |
| `ELYRA_SITE_URL` | Публічна адреса сайту. |
| `ELYRA_API_BASE` | База API для налаштування десктопу (закінчується `/api`). |
| `ELYRA_HEALTH_URL` | Адреса перевірки здоров'я. |
| `ELYRA_DEPLOY_PATH` | Шлях до checkout для деплой-ключа/GitHub Actions. |
| `ELYRA_SSH_USER` | Користувач SSH для деплой-ключа. |

Файл призначений для читання людиною й агентом; він не містить паролів чи
токенів.

## 5. Типовий перший деплой

```sh
cd /opt/elyra
bash infrastructure/deployment/setup.sh --ip <SERVER_IP>
./infrastructure/deployment/deploy.sh --backup
curl -fsS "$(sed -n 's/^ELYRA_HEALTH_URL=//p' .deploy/host.env)"
```

Далі — [перевірка виробничого розгортання](VERIFY.md). У десктопі вкажіть
**Settings → Elyra Cloud → Server URL** значення `ELYRA_API_BASE`.

## 6. Якщо IP або домен змінився

Повторно запустіть той самий скрипт; він оновить контекст і відповідні
несекретні значення в `.env.prod`:

```sh
bash infrastructure/deployment/setup.sh --ip <NEW_IP>
bash infrastructure/deployment/setup.sh --ip <NEW_IP> --domain mail.example.com --tls
```

Якщо потрібно повернутися до HTTP без TLS:

```sh
bash infrastructure/deployment/setup.sh --no-tls
```

## 7. Несправності

| Симптом | Дія |
| :--- | :--- |
| Агент не знає IP | Перевірте `.deploy/host.env`; якщо `ELYRA_IP_CONFIRMED=0`, виконайте setup з `--ip`. |
| Агент використовує `mail.example.com` | Нагадайте йому про `.deploy/host.env` або виконайте `/deploy-next`. |
| У `.env.prod` лишився `replace-with-...` | Замініть секрети або видаліть файл і повторно запустіть setup. |
| Після `--tls` сайт відкривається по HTTP | Перевірте `WEB_BIND=127.0.0.1`, DNS A-запис і логи `caddy`. |
| Контекст застарів | Повторно виконайте setup.sh з актуальним IP/доменом. |

Докладніше: [інструкція сервера](SERVER.md), [перевірка](VERIFY.md),
[огляд розгортання](../deployment.md).
