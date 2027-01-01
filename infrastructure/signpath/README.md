# Підготовка Elyra до SignPath Foundation

Інтеграція вимкнена за замовчуванням. У цьому стані ручний запуск Release Windows усе ще публікує реліз, як і раніше. **Для репетиції спершу встановіть `SIGNPATH_ENABLED=true`.** Тестуйте між релізами, коли ніхто не створює теги. Не завантажуйте ключі чи токени в репозиторій.

Збірку Windows запускайте з `main` або тегу, що відповідає версії Tauri. Завдання `build` має лише `contents: read`. Воно збирає застосунок без інсталяторів і передає два EXE за ID артефакту. Завдання `sign` отримує `actions: read` та `contents: read`, пакує інсталятори й виконує налаштовані кроки підпису. Лише `publish` отримує `contents: write`. Воно завантажує фінальний артефакт цього запуску за ID без checkout.

## Заявка

- Проєкт [Elyra](https://github.com/imtiredwhenitalk/Elyra) поширюється за [MIT](../../LICENSE). Для заявки можна використати опис «Elyra is a local-first, open-source email client for Windows and Linux built with Rust and Tauri. Windows releases include a desktop application, a launcher and MSI and NSIS installers.»
- Перевірте [умови Foundation](https://signpath.org/terms), склад команди та MFA для GitHub і SignPath. Перевірте актуальність одноосібного розподілу ролей у [Code signing policy](../../CODE_SIGNING.md). Перевірте права на залежності, іконки й Microsoft WebView2 Bootstrapper. Звірте [Privacy policy](../../PRIVACY.md) з поведінкою клієнта. Окремо перевірте автоматичні запити під час першого запуску та вимоги щодо показу політики й вимкнення передачі даних під час встановлення.
- Опублікуйте актуальні посилання на політику на сайті, сторінці завантаження й у релізах. Пройдіть [заявку Foundation](https://signpath.org/apply). Після фактичного схвалення додайте до політики обов’язкове формулювання «Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)».
- Захистіть main, релізні теги й зміни workflow. Увімкніть перевірку походження GitHub, встановіть GitHub App SignPath лише для Elyra. Дозвольте запити від потрібного репозиторію та workflow. Вимагайте підтвердження кожного запиту. Дотримуйтеся [інструкції SignPath для GitHub](https://docs.signpath.io/trusted-build-systems/github).

## Конфігурація

Створіть в одному проєкті дві [конфігурації артефактів](https://docs.signpath.io/artifact-configuration/examples) із точними slug. Файли передаються у ZIP без додаткового каталогу.

| Slug | XML | Вміст |
| --- | --- | --- |
| `elyra-binaries` | [binaries.xml](binaries.xml) | tauri-app.exe, Elyra-Launcher-x64.exe |
| `elyra-installers` | [installers.xml](installers.xml) | Elyra-latest-x64.msi, Elyra-latest-x64-setup.exe |

У GitHub → Settings → Secrets and variables → Actions задайте параметри.

| Назва | Тип | Значення |
| --- | --- | --- |
| `SIGNPATH_API_TOKEN` | Secret | Токен окремого submitter без права схвалення |
| `SIGNPATH_ORGANIZATION_ID` | Variable | ID організації SignPath |
| `SIGNPATH_PROJECT_SLUG` | Variable | Slug проєкту |
| `SIGNPATH_SIGNING_POLICY_SLUG` | Variable | Slug політики з довіреним сертифікатом і позначкою часу |
| `SIGNPATH_PUBLISHER` | Variable | Точний SimpleName сертифіката видавця з підтверджених даних SignPath |
| `SIGNPATH_ENABLED` | Variable | `true` після налаштування решти, `false` або відсутня до підключення |

## Репетиція й випуск

1. З увімкненим SignPath запустіть Release Windows вручну з main. Погодьте з Foundation дозволений для репетиції ref. Якщо політика дозволяє лише теги, ручний запуск на main не отримає підпис. Не послаблюйте політику заради тесту.
2. Звірте коміт і файли перед кожним із двох схвалень. На кожний запит відведено 3600 секунд. Після першого підпису Tauri пакує готовий EXE без повторної компіляції. Скрипт [Verify.ps1](Verify.ps1) вимагає довірений Authenticode, правильного видавця та позначку часу на кожному файлі. Самопідписаний тестовий сертифікат без довіри не пройде.
3. Ручна репетиція з увімкненим SignPath зберігає `release-windows-*` на два дні без публікації. Перевірте встановлення обох пакетів, підпис встановленого EXE, роботу лаунчера, оновлення й видалення на чистій Windows. Не розповсюджуйте `unsigned-*`.
4. Для випуску надішліть тег `vX.Y.Z`, що відповідає версії Tauri. Перевірте обидва запити ще раз. Помилка зупиняє публікацію. Хеші та [підписи Tauri](../../docs/en/desktop-updates.md) створюються для остаточних файлів. Без окремого секрету `TAURI_SIGNING_PRIVATE_KEY` маніфест оновлень не створюється.

Активація не змінює підписів попередніх версій і не гарантує відсутності попереджень SmartScreen.
