# Как доработать программу

[English](CONTRIBUTING.md) | Русский

Новые ресиверы, языки и исправления приветствуются. Сделайте форк, внесите изменения в отдельной ветке и откройте pull request. Если изменение касается звука, напишите, на каком ресивере вы его проверили.

## Сборка

Программа собирается в Linux. Понадобятся [rustup](https://rustup.rs) и пакеты Debian или Ubuntu: `gcc-mingw-w64`, `g++`, `scons`, `zlib1g-dev`, `bzip2`, `curl`, `jq` и `unzip`.

```sh
scripts/build.sh
```

Скрипт проверит код, выполнит тесты и выведет путь к установщику `AdzerSound-Setup.exe`. NSIS и VB-CABLE он скачает сам. Чтобы попробовать свою сборку, запустите установщик в Windows: он заменит установленную программу и сохранит настройки.

## Как добавить ресивер

Любой ресивер с UPnP играет, если выбрать его в меню. Но без кода для его марки программа не знает, занят ли он телевизором или приставкой, поэтому после обрыва сама его не займёт.

Допустим, ресиверы Acme сообщают своё состояние по адресу `http://<адрес>/status`. Создайте в [`src/receivers`](src/receivers) папку `acme` с таким файлом `mod.rs`:

```rust
use super::Adapter;
use crate::Result;
use crate::upnp::PATIENCE;
use std::net::IpAddr;

pub struct Acme;

impl Adapter for Acme {
    fn serves(&self, maker: &str) -> bool {
        maker.contains("acme")
    }

    fn on_network(&self, address: IpAddr) -> Result<bool> {
        let request = ureq::get(format!("http://{address}/status"));
        let request = request.config().timeout_global(Some(PATIENCE)).build();
        let status = request.call()?.body_mut().read_to_string()?;
        Ok(status.contains("power=on") && status.contains("input=network"))
    }
}
```

Затем добавьте его в список в [`src/receivers/mod.rs`](src/receivers/mod.rs):

```rust
mod acme;
mod denon;

const ADAPTERS: [&dyn Adapter; 2] = [&acme::Acme, &denon::Denon];
```

Обязателен только `serves`:

| Метод | На что отвечает |
|---|---|
| `serves` | Та ли это марка? Название производителя приходит строчными буквами |
| `on_network` | Включён ли ресивер и выбран ли на нём сетевой вход? |
| `sounding` | Есть ли на входе ресивера сигнал? Если музыка идёт, а сигнала нет, программа увеличивает задержку или запускает поток заново |
| `head` | В каком виде отдавать звук: тип MIME, длина и заголовок файла. По умолчанию — RF64 |
| `reserve` | Какая задержка нужна качеству, для которого её ещё не измерили? |

Полный пример — [`denon`](src/receivers/denon/mod.rs).

## Как добавить язык

Скопируйте один из наборов в [`src/text.rs`](src/text.rs), переведите его и добавьте в `LANGUAGES`:

```rust
pub static LANGUAGES: [Text; 3] = [
    // английский и русский
    Text {
        code: "de",
        name: "Deutsch",
        point: ",",
        // остальные строки
    },
];
```

Если пропустить строку, программа не соберётся.

## Как сделать свою версию

| Что изменить | Где искать |
|---|---|
| меню | `src/tray.rs` |
| цвета значка | `src/palette.rs`, их названия — в `src/text.rs` |
| рисунок значка | `build.rs` |
| список качеств | `src/format.rs` |
| как подбирается задержка | `src/lag.rs` |
| установщик | `installer/setup.nsi` |

Например, чтобы добавить розовый значок, допишите в `COLOURS` файла `src/palette.rs` строку с двумя оттенками, для тёмной и для светлой панели задач:

```rust
("pink", ["#ff5fa2", "#d6246e"]),
```

Измените длину списка с 7 на 8 и добавьте название цвета в `colours` каждого языка.

Если включить в форке GitHub Actions, они будут собирать установщик и проверять его на Windows после каждого push. Чтобы опубликовать выпуск, укажите версию в `Cargo.toml`, выполните `cargo update --workspace`, сделайте коммит и отправьте тег с той же версией:

```sh
git tag v0.2.0
git push origin v0.2.0
```

[Лицензия MIT](LICENSE) всё это разрешает, если сохранить её текст. У VB-CABLE свои условия, они описаны на [vb-cable.com](https://vb-cable.com).
