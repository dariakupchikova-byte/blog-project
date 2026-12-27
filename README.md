# Blog Project

Система блога на Rust, организованная как Cargo Workspace. Проект объединяет бэкенд с двойным транспортным слоем (HTTP REST и gRPC), общую клиентскую библиотеку, консольную утилиту и браузерный фронтенд на WebAssembly.

## Архитектура и состав Workspace

Проект разделён на четыре крейта:

1. **`blog-server`** — основной бэкенд-сервис (построен по слоистой архитектуре: `domain`, `application`, `data`, `infrastructure`, `presentation`):
   - **HTTP API (`actix-web`, порт `8080`)**: REST-эндпоинты для регистрации, входа и CRUD-операций с постами, защита защищённых маршрутов через Bearer JWT middleware и настроенный CORS.
   - **gRPC API (`tonic`, порт `50051`)**: реализация `BlogService` по контракту из `proto/blog.proto` с передачей JWT через метаданные (`authorization: Bearer <token>`).
   - **Хранение данных (`sqlx` + PostgreSQL)**: пул соединений, автоматическое применение SQL-миграций при старте сервера и хеширование паролей через `argon2`.
2. **`blog-client`** — клиентская библиотека (`rlib`), предоставляющая единый фасад `BlogClient` поверх двух транспортов (`Transport::Http` на базе `reqwest` и `Transport::Grpc` на базе `tonic`). Использует ту же схему `blog-server/proto/blog.proto` без дублирования файла.
3. **`blog-cli`** — консольный клиент на базе `clap`, использующий `blog-client`. Позволяет выполнять все операции через HTTP или gRPC (флаг `--grpc`) и автоматически сохраняет полученный JWT-токен в локальный файл `.blog_token`.
4. **`blog-wasm`** — браузерный клиент, компилируемый в WebAssembly (`wasm-bindgen`, `gloo-net`, `web-sys`). Взаимодействует с HTTP API сервера напрямую, хранит токен в `localStorage` и рендерит интерфейс в `index.html`.

### Схема взаимодействия

```text
[ Браузер (index.html + blog-wasm) ] ──HTTP/JSON──┐
                                                  ▼
[ Терминал (blog-cli) ] ──► [ blog-client ] ──► [ blog-server (:8080 HTTP / :50051 gRPC) ] ──► [ PostgreSQL ]
```

---

## Предварительные требования

- **Rust** (актуальная stable-версия с `cargo`)
- **PostgreSQL** (версия 14 или выше)
- **Protobuf Compiler (`protoc`)** — нужен для генерации gRPC-кода в `blog-server` и `blog-client`:
  ```bash
  # Ubuntu / Debian / WSL
  sudo apt update && sudo apt install -y protobuf-compiler
  ```
- **Инструменты для WASM-фронтенда**:
  ```bash
  cargo install wasm-pack
  ```

---

## Настройка окружения и базы данных

### 1. Подготовка PostgreSQL

Запустите сервер PostgreSQL и создайте базу данных `blog_db`:

```bash
sudo service postgresql start
sudo -u postgres psql -c "ALTER USER postgres WITH PASSWORD 'postgres';"
sudo -u postgres psql -c "CREATE DATABASE blog_db;"
```

### 2. Генерация JWT-секрета и настройка `.env`

Сгенерируйте случайный секретный ключ длиной не менее 32 символов:

```bash
openssl rand -hex 32
```

Создайте файл `blog-server/.env` (можно скопировать из `blog-server/.env.example`) и укажите параметры подключения:

```env
DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/blog_db
JWT_SECRET=<вставьте_сгенерированный_ключ>
HTTP_ADDR=0.0.0.0:8080
GRPC_ADDR=0.0.0.0:50051
RUST_LOG=info,blog_server=debug
```

---

## Сборка и запуск компонентов

### 1. Сборка всего Workspace

Из корневой директории `blog-project/`:

```bash
cargo build --workspace
```

### 2. Запуск сервера (`blog-server`)

Запускайте из папки `blog-server`, чтобы подхватился файл `.env`. При запуске автоматически выполнятся миграции из `blog-server/migrations/`:

```bash
cd blog-server
cargo run
```

После запуска сервер принимает запросы по адресам:
- HTTP REST API: `http://127.0.0.1:8080`
- gRPC API: `http://127.0.0.1:50051`

### 3. Сборка и запуск WASM-фронтенда (`blog-wasm`)

В новом терминале из корневой директории `blog-project/`:

```bash
wasm-pack build blog-wasm --target web
python3 -m http.server 8000
```

Откройте в браузере: `http://localhost:8000`

### 4. Использование CLI-клиента (`blog-cli`)

CLI можно запускать через `cargo run -p blog-cli -- <команда>` или напрямую через собранный бинарник `./target/debug/blog-cli`.

---

## Сценарии проверки функциональности

### Сценарий 1: Проверка HTTP API через `curl`

1. **Регистрация нового пользователя:**
   ```bash
   curl -s -X POST http://127.0.0 \
     -H "Content-Type: application/json" \
     -d '{"username": "alice", "email": "alice@example.com", "password": "password123"}'
   ```

2. **Вход и сохранение токена в переменную окружения:**
   ```bash
   TOKEN=\$(curl -s -X POST http://127.0.0 \
     -H "Content-Type: application/json" \
     -d '{"username": "alice", "password": "password123"}' | jq -r '.token')
   ```

3. **Создание поста (требуется JWT):**
   ```bash
   curl -s -X POST http://127.0.0 \
     -H "Content-Type: application/json" \
     -H "Authorization: Bearer \$TOKEN" \
     -d '{"title": "Заголовок через curl", "content": "Текст нового поста"}'
   ```

4. **Получение списка постов и конкретного поста (публичные маршруты):**
   ```bash
   curl -s "http://127.0.0"
   curl -s http://127.0.0
   ```

5. **Обновление и удаление поста (требуется JWT автора):**
   ```bash
   curl -s -X PUT http://127.0.0 \
     -H "Content-Type: application/json" \
     -H "Authorization: Bearer \$TOKEN" \
     -d '{"title": "Обновлённый заголовок", "content": "Новый текст"}'

   curl -i -X DELETE http://127.0.0 \
     -H "Authorization: Bearer \$TOKEN"
   ```

### Сценарий 2: Проверка через `blog-cli` (HTTP и gRPC)

```bash
# Регистрация и вход (токен автоматически сохранится в .blog_token)
cargo run -p blog-cli -- register --username "ivan" --email "ivan@example.com" --password "secret123"
cargo run -p blog-cli -- login --username "ivan" --password "secret123"

# CRUD по HTTP
cargo run -p blog-cli -- create --title "Первый пост" --content "Контент поста"
cargo run -p blog-cli -- list --limit 20 --offset 0
cargo run -p blog-cli -- get --id 1
cargo run -p blog-cli -- update --id 1 --title "Изменённый заголовок"

# CRUD по gRPC (использует тот же токен из .blog_token)
cargo run -p blog-cli -- create --title "gRPC пост" --content "Создано через tonic" --grpc
cargo run -p blog-cli -- list --grpc
cargo run -p blog-cli -- delete --id 2 --grpc
```

### Сценарий 3: Проверка в браузере (WASM-фронтенд)

1. Откройте `http://localhost:8000` при запущенном `blog-server`.
2. Убедитесь, что отображается статус **«Не авторизован»** и список существующих постов.
3. Зарегистрируйте пользователя через форму **«Регистрация»** — статус изменится на **«Авторизован»**, токен сохранится в `localStorage` под ключом `blog_token`, и появится форма создания поста.
4. Создайте новый пост, отредактируйте его (нажав на заголовок или кнопку **«Редактировать»**) и удалите кнопкой **«Удалить»**.
5. Нажмите **«Выйти»** и зайдите под другим пользователем — кнопки редактирования и удаления у чужих постов будут скрыты.
