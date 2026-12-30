# Разработка

[English](CONTRIBUTING.md) | Русский

## Сборка

Debian или Ubuntu, [rustup](https://rustup.rs):

```sh
sudo apt install gcc-mingw-w64 g++ scons zlib1g-dev bzip2 curl jq unzip
scripts/build.sh
```

Последняя строка вывода — путь к установщику.

## Ресивер

Марка со своим адаптером занимается сама после обрыва, остальные — выбором в меню. Адаптер — реализация `Adapter` в [`src/receivers`](src/receivers/mod.rs) и строка в `ADAPTERS`, образец — [`denon`](src/receivers/denon/mod.rs).

- `serves` — марка по названию производителя строчными буквами, обязателен
- `on_network` — ресивер включён на сетевом входе
- `sounding` — на входе есть сигнал
- `head` — тип MIME, длина и заголовок потока
- `reserve` — задержка для ещё не измеренного качества

## Язык

Набор строк в `LANGUAGES` файла [`src/text.rs`](src/text.rs).

## Выпуск

Версия в `Cargo.toml`, `cargo update --workspace`, коммит и тег `v` с той же версией: установщик соберёт и опубликует GitHub Actions.
