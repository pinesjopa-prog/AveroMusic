# Как участвовать в разработке Avero Music

Спасибо за желание помочь проекту! Ниже — короткая инструкция, чтобы быстро запуститься и не сломать `master`.

## 1. Подготовка окружения (Windows)

Установи:
- **Node.js** (LTS, v20+)
- **Rust** (`rustup`, stable toolchain для `x86_64-pc-windows-msvc`)
- **Visual Studio Build Tools** (Desktop development with C++)
- **WebView2 Runtime** (обычно уже есть в Windows 10/11)

> **Совет для PowerShell 5.1:** если `npm` блокируется ExecutionPolicy, используй `npm.cmd` и `npx.cmd`.
>
> **Антивирус:** некоторые антивирусы (например, Kaspersky) могут ложно ругаться на временный `build_script_build.exe` при сборке Rust. Добавь папку `src-tauri/target` в исключения.

## 2. Запуск и проверка перед PR

```powershell
# Установка зависимостей
npm.cmd install

# Запуск в режиме разработки
npm.cmd run tauri dev
```

Перед открытием Pull Request **обязательно** проверь, что проходят все три команды:

```powershell
npm.cmd run typecheck
npm.cmd run build
cargo check --manifest-path src-tauri/Cargo.toml
```

Эти же проверки автоматически запускаются в **GitHub Actions CI** на каждом PR.

## 3. Ветки и Pull Request

- Основная релизная ветка: **`master`** — напрямую туда не пушим.
- Рабочая ветка разработки: **`dev`** — **все задачи делаем от неё и PR открываем в `dev`**.

```powershell
git checkout dev
git pull origin dev
git checkout -b fix/short-description   # или feat/short-description

# ...правки и проверки...

git add -A
git commit -m "fix: короткое описание"
git push -u origin fix/short-description
```

После пуша открой Pull Request на GitHub с базовой веткой **`dev`** (не `master`!) и укажи номер задачи в описании (`Closes #123`).

## 4. Безопасность и приватность

Никогда не коммить:
- `auth.json`, `settings.json`, `external_likes.json` и любые OAuth-токены;
- папку `src-tauri/target/` и временные файлы сборки.

## 5. Стиль коммитов

- `fix:` — исправление бага
- `feat:` — новая функция
- `refactor:` — рефакторинг без изменения поведения
- `docs:` — документация
- `chore:` — конфиги, CI, релизы
