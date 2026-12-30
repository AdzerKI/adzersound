# Разработка

[English](CONTRIBUTING.md) | Русский

## Сборка

Debian или Ubuntu, [rustup](https://rustup.rs):

```sh
sudo apt install gcc-mingw-w64 g++ scons zlib1g-dev bzip2 curl jq unzip
scripts/build.sh
```

Последняя строка вывода — путь к установщику.

## Оборудование

После обрыва звук возобновляется сам только у марок с адаптером. Адаптер — реализация `Adapter` в [`src/receivers`](src/receivers/mod.rs) и строка в `ADAPTERS`, образец — [`denon`](src/receivers/denon/mod.rs).

- `makers` — названия производителей, обязателен
- `section`, `usual` — раздел марки в `AdzerSound.toml` и умолчания из `parameters.toml` рядом с адаптером, обязательны
- `on_network` — питание включено, выбран сетевой вход
- `sounding` — на входе есть сигнал
- `head` — тип MIME, длина и заголовок потока
- `reserve` — задержка для ещё не измеренного качества

Умолчания марки:

- `delay` — начальная задержка по битам; качество без неё не урезается — марка после урезания теряет звук
- `settle` — срок от начала либо обрыва до урезания к `delay`; без него поток открывается тишиной, отправленной разом, и звук идёт следом сразу с этой задержкой
- `rise` — прибавка к задержке после повторного обрыва, по битам

Имена и пределы параметров — `LIMITS` файла [`src/parameters.rs`](src/parameters.rs).

## Язык

Набор строк в `LANGUAGES` файла [`src/text.rs`](src/text.rs).

## Выпуск

Версия в `Cargo.toml`, `cargo update --workspace`, коммит и тег `v` с той же версией. Установщик соберёт и опубликует GitHub Actions.
