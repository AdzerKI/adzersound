# AdzerSound

[![CI](https://github.com/AdzerKI/adzersound/actions/workflows/ci.yml/badge.svg)](https://github.com/AdzerKI/adzersound/actions/workflows/ci.yml)

[English](README.md) | Русский

Windows-приложение для вывода звука Hi-Res на AV-ресиверы и другое оборудование с UPnP (DLNA) по сети.

![Меню AdzerSound](assets/menu.png)

## Возможности

- звук до 24 бит 192 кГц без потерь, в WAV или FLAC
- минимальная задержка
- громкость ресивера регулируется прямо в Windows, как у обычных колонок
- задержку и другие параметры можно изменить в меню «Расширенные настройки…»

## Требования

- Windows 10 или новее, 64 бита
- AV-ресивер или другое оборудование с UPnP (DLNA) в той же сети, LAN или Wi-Fi; проверено на Denon AVR-X1800H и телевизоре TCL 85C8L
- [VB-CABLE](https://vb-cable.com) (donationware), устанавливается вместе с программой

## Установка

1. Запустите [`AdzerSound-Setup.exe`](https://github.com/AdzerKI/adzersound/releases/latest/download/AdzerSound-Setup.exe). Если Windows его остановит: «Подробнее» → «Выполнить в любом случае».
2. Нажмите на значок у часов и выберите ресивер. Если ресивер только что включён, подключение займёт около минуты. Чтобы отключиться, выберите его ещё раз.

## Разработка

[CONTRIBUTING.ru.md](CONTRIBUTING.ru.md)

## Лицензия

[MIT](LICENSE)
