# AdzerSound

[![CI](https://github.com/AdzerKI/adzersound/actions/workflows/ci.yml/badge.svg)](https://github.com/AdzerKI/adzersound/actions/workflows/ci.yml)

English | [Русский](README.ru.md)

A Windows app that streams Hi-Res sound to AV receivers and other UPnP (DLNA) equipment over the network.

![AdzerSound menu](assets/menu.png)

## Features

- lossless sound up to 24 bit 192 kHz, in WAV or FLAC
- minimal delay
- the receiver volume is set right in Windows, like that of ordinary speakers
- the delay and other settings can be changed in "Advanced settings…"

## Requirements

- 64-bit Windows 10 or later
- an AV receiver or other UPnP (DLNA) equipment on the same network, LAN or Wi-Fi; tested with Denon AVR-X1800H and TCL 85C8L TV
- [VB-CABLE](https://vb-cable.com) (donationware), installed with the program

## Installation

1. Run [`AdzerSound-Setup.exe`](https://github.com/AdzerKI/adzersound/releases/latest/download/AdzerSound-Setup.exe). If Windows stops it: "More info" → "Run anyway".
2. Click the icon next to the clock and choose the receiver. If the receiver has just been turned on, connecting takes about a minute. To disconnect, choose it again.

## Development

[CONTRIBUTING.md](CONTRIBUTING.md)

## License

[MIT](LICENSE)
