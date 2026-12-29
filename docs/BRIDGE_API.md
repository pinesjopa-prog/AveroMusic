# Avero Music Bridge API (v1)

Локальный HTTP/1.1 API для интеграции **Avero Music** с **Avero Browser** (и другими локальными клиентами экосистемы Avero).

## Обнаружение (Discovery)

При запуске Avero Music поднимает HTTP-сервер на `127.0.0.1:0` (случайный свободный порт) и записывает файл:

```text
%LOCALAPPDATA%\Avero\music-bridge.json
```

Формат файла:

```json
{
  "version": "1",
  "port": 54321,
  "token": "<64-hex-chars>",
  "pid": 12345
}
```

## Авторизация

Каждый запрос должен содержать HTTP-заголовок:

```http
X-Avero-Token: <token>
```

При отсутствии или несовпадении токена сервер возвращает `401 Unauthorized`.

## Эндпоинты

### `GET /v1/ping`
Проверка доступности плеера.

Ответ:
```json
{
  "ok": true,
  "app": "Avero Music",
  "version": "0.1.0"
}
```

### `GET /v1/state`
Текущее состояние воспроизведения.

Ответ:
```json
{
  "playing": true,
  "pausedByBrowser": false,
  "positionMs": 42000,
  "durationMs": 215000,
  "volume": 0.72,
  "track": {
    "id": "123456",
    "title": "Название трека",
    "artist": "Исполнитель",
    "album": "Альбом",
    "coverUrl": "https://...",
    "liked": true
  }
}
```

### `POST /v1/control`
Управление плеером.

Тело запроса:
```json
{ "action": "play" }
```

Допустимые значения `action`:
- `play` — продолжить воспроизведение (сбрасывает `pausedByBrowser`)
- `pause` — поставить на паузу (сбрасывает `pausedByBrowser`)
- `toggle` — переключить play/pause (сбрасывает `pausedByBrowser`)
- `next` — следующий трек
- `prev` — предыдущий трек
- `like` — переключить лайк текущего трека
- `focus` — показать и активировать окно Avero Music

### `POST /v1/smart-pause`
Умная пауза при воспроизведении видео/аудио в браузере.

Тело запроса:
```json
{ "active": true }
```

- `active: true` — если музыка играет, ставит на паузу и выставляет `pausedByBrowser: true`.
- `active: false` — возобновляет музыку только если она была поставлена на паузу браузером (`pausedByBrowser: true`).

### `POST /v1/seek`
Перемотка текущего трека.

Тело запроса:
```json
{ "positionMs": 60000 }
```
