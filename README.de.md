<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Gale Speed Logo">

<h1>Gale Speed</h1>

Misst das Netzwerk zwischen zwei Ihrer Rechner: TCP- und UDP-Durchsatz, Verlust, Jitter und wie stark die Latenz unter Last steigt.

[Website](https://gale-speed.nafru.com/en/) | [Download](https://github.com/0furkancolak/gale-speed/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Aktuelle Version](https://img.shields.io/github/v/release/0furkancolak/gale-speed)](https://github.com/0furkancolak/gale-speed/releases/latest)
[![CI-Status](https://github.com/0furkancolak/gale-speed/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/gale-speed/actions/workflows/ci.yml)
[![Lizenz: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

![Terminalausgabe von Gale Speed: TCP-Upload und -Download mit einer Zeile pro Sekunde, Zusammenfassung sowie Latenz im Leerlauf und unter Last](docs/ekran.png)

## Warum

Das Kopieren auf Ihren Server dauert, oder Videoanrufe stocken, sobald jemand eine Datei hochlädt. Ein Internet-Speedtest misst die Leitung zu einem fremden Server und sagt nichts über das Netz zwischen Ihren eigenen beiden Rechnern.

Gale Speed läuft auf beiden, einmal als Server und einmal als Client, ähnlich wie ein kleines iperf3. Neben der Geschwindigkeit misst es, wie stark die Latenz steigt, während die Leitung ausgelastet ist, und gibt dem Unterschied eine Note, die bei A+ beginnt.

## Funktionen

- **TCP in beide Richtungen:** Geschwindigkeit pro Sekunde, Zusammenfassung, Neuübertragungen und Paketumlaufzeit.
- **UDP mit gewählter Rate:** Verlust, vertauschte Reihenfolge, Duplikate und Jitter.
- **Latenz im Leerlauf und unter Last**, mit Note und einer Einschätzung für Videoanrufe, Onlinespiele und 4K-Streaming.
- **Eine Live-Ansicht im Terminal**, einfache Zeilen, wenn die Ausgabe kein Terminal ist, oder ein JSON-Dokument.
- **Aufzeichnung über die Zeit:** `monitor` misst in Abständen und ergänzt eine CSV-Datei, `history` und `compare` zeigen gespeicherte Ergebnisse.
- **Kleine Helfer:** `ping` nur für die Latenz, `mtu` für das größte Paket auf dem Weg, `discover` zum Finden von Servern im lokalen Netz.
- **Es bleibt auf Ihren Rechnern.** Es gibt keinen fremden Dienst, und ein gemeinsamer Schlüssel kann festlegen, wer Ihren Server nutzen darf.

## Installation

**macOS und Linux** mit [Homebrew](https://brew.sh). Das Mac-Paket läuft auf Apple Silicon und Intel:

```sh
brew install 0furkancolak/tap/gale-speed
```

**Windows** mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install gale-speed
```

**Installationsprogramme und Archive** stehen auf der [Seite der aktuellen Version](https://github.com/0furkancolak/gale-speed/releases/latest):

| System | Datei |
| --- | --- |
| Windows (x86_64) | `-setup.exe` |
| Debian und Ubuntu (x86_64) | `.deb` |
| Andere Linux-Systeme (x86_64, glibc 2.35 oder neuer) | `.tar.gz` |

Das Mac-Paket ist signiert und von Apple freigegeben. Die Windows-Dateien sind nicht signiert, deshalb warnt Windows beim Öffnen einer von Hand heruntergeladenen Datei. Mit `SHA256SUMS` auf derselben Seite können Sie einen Download prüfen.

Das Programm muss auf beiden Rechnern installiert sein, in Versionen mit demselben Protokoll.

**Aus dem Quellcode** mit Rust (gebaut und getestet mit 1.97):

```sh
git clone https://github.com/0furkancolak/gale-speed
cd gale-speed
cargo install --locked --path .
```

## Schnellstart

Starten Sie den Server auf dem ersten Rechner. Ohne `--bind` ist er nur von diesem Rechner aus erreichbar. Die Firewall muss Port 5210 für TCP und UDP erlauben:

```sh
gale-speed server --bind 0.0.0.0
```

Messen Sie vom zweiten Rechner aus, mit der Adresse des ersten:

```sh
gale-speed client 192.168.1.20                         # TCP, erst Upload, dann Download
gale-speed client 192.168.1.20 --udp --rate 50M        # Verlust und Jitter über UDP
gale-speed ping 192.168.1.20                           # nur die Latenz
gale-speed client 192.168.1.20 --save                  # speichert das Ergebnis
gale-speed compare                                     # vergleicht die letzten zwei gespeicherten
```

`q` schließt die Live-Ansicht. Wenn nur Ihre eigenen Clients Zugang haben sollen, verwenden Sie eine Schlüsseldatei, die auf beiden Rechnern liegt:

```sh
(umask 077; openssl rand -hex 32 > gale.key)
gale-speed server --bind 0.0.0.0 --key-file gale.key
gale-speed client 192.168.1.20 --key-file gale.key
```

## Grenzen

- **Nichts wird verschlüsselt.** Der Schlüssel legt nur fest, wer einen Test starten darf. Ohne Schlüssel kann das jeder, der den Server erreicht.
- **Zwischen zwei getrennten Rechnern, über WLAN und durch NAT wurde es noch nicht getestet.** Die Genauigkeit wurde auf einem Linux-Rechner an künstlichen Leitungen mit bekannter Rate, Verzögerung und bekanntem Verlust geprüft.
- Unter macOS und Windows lief es nur über Loopback. Unter Windows hat es niemand von Hand benutzt, und dort prüft das Programm nicht, wer die Schlüsseldatei lesen kann. Der Intel-Teil des Mac-Pakets wurde nur mit Rosetta gestartet, nie auf einem echten Intel-Mac benutzt.
- Das Ergebnis beschreibt die Leitung zwischen den beiden Rechnern, nicht Ihren Internetanschluss.
- Die Schwellen der Noten sind eine eigene Wahl des Programms und kein Standard.
- Bei hohen UDP-Raten kann der Verlust vom empfangenden Rechner stammen und nicht vom Netz.
- Der Server führt immer nur einen Test aus. Andere Clients warten in einer Schlange.
- `discover` funktioniert nur im lokalen IPv4-Netz.

Mehr dazu in der [vollständigen Liste](docs/usage.md#limits) und beim [Genauigkeitstest](docs/usage.md#accuracy-trial) (beide auf Englisch).

## Dokumentation

- [Referenz](docs/usage.md) (auf Englisch): alle Optionen, die Noten, der Ablauf der Messung und die Prüfung der Genauigkeit
- [CHANGELOG.md](CHANGELOG.md): Änderungen in jeder Version

## Mitarbeit

Sie haben einen Fehler gefunden oder vermissen etwas? Eröffnen Sie ein [Issue](https://github.com/0furkancolak/gale-speed/issues). Führen Sie vor einem Pull Request die Tests aus:

```sh
cargo test
```

Melden Sie Sicherheitslücken bitte nicht in einem öffentlichen Issue. Der vertrauliche Weg steht in [SECURITY.md](SECURITY.md). Für alles andere gibt es die [Kontaktseite von Nafru](https://nafru.com/de/kontakt).

## Unterstützung

Gale Speed ist kostenlos, und alle Funktionen bleiben es, ob Sie das Projekt unterstützen oder nicht. Wenn es Ihnen nützt, können Sie die Arbeit über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen.

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der enthaltenen Bibliotheken stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
