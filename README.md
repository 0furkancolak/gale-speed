<img src="assets/logo/logo.svg" width="128" alt="gale-speed logosu: rüzgârda gerilmiş çizgili rüzgâr tulumu">

# gale-speed

[English](README.en.md)

İki makine arasındaki ağın hızını ve kaybını ölçen küçük bir komut satırı programı (küçük iperf3).

- **TCP:** her iki yönde hız, saniyelik ara satırlar, özet, işletim sisteminin saydığı yeniden iletim ve RTT.
- **UDP:** belirlenen hedef hızda kayıp, sıra bozulması, yinelenen paket ve jitter.
- **Gecikme:** hat boştayken ve yük altındayken gidiş dönüş süresi, ikisinin farkı ve bundan çıkan not.
- **Canlı ekran:** büyük hız değeri, yön başına grafik ve gecikme. Çıktı terminal değilse düz satırlar.
- Paralel akışlar, aynı anda iki yön, hız hedefi, belirli miktarda veri, paylaşılan anahtar, sunucuda sıra.
- `ping`, `mtu`, `discover`, `monitor`, `history`, `compare` komutları ve kabuk tamamlama.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile. Mac paketi Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install 0furkancolak/tap/gale-speed
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install gale-speed
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/gale-speed/releases/latest): Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

### Paketten

Yayımlanan sürümlerin paketleri [Releases](https://github.com/0furkancolak/gale-speed/releases) sayfasındadır: Mac (Apple Silicon ve Intel) ve Windows (x86-64) için `.zip`, x86-64 Linux için `.tar.gz` (Ubuntu 22.04 üzerinde derlenir, glibc 2.35 veya yenisi gerekir). Programın iki makinede de bulunması gerekir.

```sh
tar -xzf gale-speed-*-x86_64-unknown-linux-gnu.tar.gz
sudo install gale-speed-*-x86_64-unknown-linux-gnu/gale-speed /usr/local/bin/
```

İndirilen dosyayı aynı sayfadaki `SHA256SUMS` ile karşılaştırabilirsiniz. Mac paketi imzalı ve Apple onaylıdır. Windows paketi imzasızdır, elle indirilirse Windows ilk açılışta uyarır.

### Kaynaktan

Rust 1.97 ile derlenip denendi (daha eski sürümler denenmedi). Ağ kodu standart kütüphaneyi kullanır; ek kütüphaneler [Bağımlılıklar](#bağımlılıklar) başlığında yazılıdır.

```sh
git clone https://github.com/0furkancolak/gale-speed
cd gale-speed
cargo install --locked --path .
```

Bu komut `gale-speed`'i `~/.cargo/bin` dizinine kurar; dizin `PATH` içinde olmalıdır. Kurmadan denemek için `cargo build --release` sonrasında `./target/release/gale-speed` yolunu kullanabilirsiniz.

## Çalıştırma

Bir makinede sunucu açılır. Varsayılan adres `127.0.0.1` olduğu için başka makinelerden erişim ayrıca belirtilir:

```sh
gale-speed server --bind 0.0.0.0
```

Diğer makineden ölçüm yapabilirsiniz (`192.168.1.20` örnek bir adrestir):

```sh
gale-speed client 192.168.1.20                              # TCP, önce gönderme sonra alma
gale-speed client 192.168.1.20 --direction download         # yalnızca sunucudan istemciye
gale-speed client 192.168.1.20 --direction both --parallel 4  # aynı anda iki yön, yön başına 4 akış
gale-speed client 192.168.1.20 --omit 2 --json > sonuc.json   # ilk 2 saniye sayılmaz
gale-speed client 192.168.1.20 --udp --rate 50M --time 5 --parallel 4
gale-speed client 192.168.1.20 --rate 20M                     # TCP, yön başına 20 Mbit/s hedef
gale-speed client 192.168.1.20 --bytes 500M --save            # 500 MB ulaşınca biter, sonuç saklanır
gale-speed ping 192.168.1.20                                  # yalnızca gecikme
gale-speed mtu 192.168.1.20                                   # yol MTU'su
```

Terminalde canlı ekran açılır; `q`, `Esc` veya `Ctrl-C` ile durdurabilirsiniz. Test bitince ekran kapanır ve özet yazılır. `--plain` ile her zaman düz satır alabilirsiniz.

Aynı makinede (loopback) `--direction both --parallel 2 --plain` ve UDP ile alınmış gerçek bir çıktı:

```text
TCP upload and download at the same time with 127.0.0.1:5393, 2 s, 2 parallel streams
  upload     0.0 -   1.0 s      3.89 GB   31.09 Gbit/s
  download   0.0 -   1.0 s      4.47 GB   35.77 Gbit/s
  upload     1.0 -   2.0 s      4.69 GB   37.59 Gbit/s
  download   1.0 -   2.0 s      4.93 GB   39.43 Gbit/s
  Upload:
    Stream 1: 4.02 GB received in 2.00 s, 16.07 Gbit/s, 12 retransmitted, RTT 0.19 ms
    Stream 2: 4.57 GB received in 2.00 s, 18.26 Gbit/s, 15 retransmitted, RTT 0.17 ms
    Summary: 8.58 GB received in 2.00 s, 34.33 Gbit/s
    Sender's system: 27 retransmitted, RTT 0.18 ms
  Download:
    Stream 1: 5.56 GB received in 2.00 s, 22.25 Gbit/s, 8 retransmitted, RTT 0.15 ms
    Stream 2: 3.84 GB received in 2.00 s, 15.35 Gbit/s, 0 retransmitted, RTT 0.18 ms
    Summary: 9.40 GB received in 2.00 s, 37.60 Gbit/s
    Sender's system: 8 retransmitted, RTT 0.16 ms
  Latency idle:       min 0.03, average 0.03, p95 0.03, variation 0.00 ms (20 samples)
  Latency under load: min 0.02, average 0.04, p95 0.23, variation 0.04 ms (17 samples)
  Average latency added by the load: +0.01 ms
Grade A+: the load adds 0.0 ms of latency
  Video calls   suitable
  Online games  suitable
  4K streaming  suitable
UDP upload with 127.0.0.1:5393, 2 s, target 50.00 Mbit/s, 1200 byte packets
     0.0 -   1.0 s      6.30 MB   50.00 Mbit/s
     1.0 -   2.0 s      6.20 MB   49.99 Mbit/s
  Summary: 50.00 Mbit/s sent, 50.00 Mbit/s received
  Lost 0 of 10416 packets (0.00%)
  Reordered 0, duplicates 0, jitter 0.002 ms
  Latency idle:       min 0.03, average 0.04, p95 0.07, variation 0.01 ms (20 samples)
  Latency under load: min 0.05, average 0.13, p95 0.21, variation 0.06 ms (16 samples)
  Average latency added by the load: +0.09 ms
Assessment: none, because only TCP without --rate and --buffer fills the line
```

| `client` seçeneği | Anlamı | Varsayılan |
| --- | --- | --- |
| `--port` | sunucunun TCP ve UDP portu | `5210` |
| `--key-file` | paylaşılan anahtarın dosyası | yok |
| `--direction` | `each`: önce gönderme sonra alma, `upload`, `download`, `both`: aynı anda iki yön | `each` |
| `--time`, `--duration` | her testin ölçülen süresi, 1-300 saniye | `10` |
| `--bytes` | yön başına bu kadar veri ulaşınca biter (`500M`, `2G`), akış başına en az `1M`; `--time` üst sınır olur. Yalnızca TCP | yok |
| `--omit` | ölçümden önce akıtılan ama sayılmayan süre, 0-60 saniye | `0` |
| `--parallel` | yön başına akış, 1-16 | `1` |
| `--rate` | yön başına hedef hız, 10K-10G bit/s, tam sayı (1,5M yerine `1500K`; `K`, `M`, `G` ondalıktır), akışlara bölünür | UDP: `10M`, TCP: sınırsız |
| `--buffer` | TCP soket tamponu, 4K-64M bayt; pencereyi sınırlar | sistemin seçimi |
| `--udp` | TCP yerine UDP ölçümü | kapalı |
| `--payload` | UDP yük boyutu, 64-8972 bayt | `1200` |
| `--plain`, `--json` | canlı ekran yerine satırlar, ya da sonda tek bir JSON belgesi | otomatik |
| `--save` | sonucu `history` ve `compare` için saklar | kapalı |

| `server` seçeneği | Anlamı | Varsayılan |
| --- | --- | --- |
| `--bind`, `--port` | dinlenecek adres ve port (`0`: boş port seçilir) | `127.0.0.1`, `5210` |
| `--key-file` | yalnızca bu anahtarı bilen istemciler kabul edilir | yok |
| `--max-wait` | bir istemcinin sırada en çok beklediği süre, 0-3600 saniye | `60` |
| `--max-duration` | istenebilecek en uzun test, sayılmayan süre dahil, 1-360 saniye | `360` |
| `--discoverable`, `--discovery-port` | `discover` sorularını yanıtlar | kapalı, `5211` |

Diğer komutların seçenekleri `gale-speed --help` çıktısındadır.

Çıkış kodu başarıda `0`, çalışma hatasında `1`, yanlış argümanda `2` olur. Sunucu `Ctrl-C` ile kapatılır. Güvenlik duvarında seçilen portun hem TCP hem UDP için açık olması gerekir.

Sürümü `gale-speed --version` ile görebilirsiniz. Sunucu her testi standart hataya UTC zamanıyla yazar.

`--json` ile her test `tests` listesinde yer alır: `upload` ve `download` sonuçları (TCP'de `streams` ile akış başına), `latency.idle`, `latency.loaded` ve `intervals`. Test başarısız olursa belgede `error` alanı bulunur, çıkış kodu yine `1` olur.

Belgedeki `assessment` alanı notu ve uygunlukları, `time` alanı UTC zamanını içerir.

IPv6 için sunucuyu `--bind ::` ile açıp istemciye IPv6 adresini köşeli ayraçsız yazabilirsiniz.

### Paylaşılan anahtar

Anahtar en az 16 karakterdir ve iki tarafta da dosyadan ya da `GALE_SPEED_KEY` değişkeninden okunur. Komut satırı diğer kullanıcılara göründüğü için argüman olarak verilemez. Dosyaya başka kullanıcıların erişimi varsa program onu reddeder.

```sh
(umask 077; openssl rand -hex 32 > gale.key)   # aynı dosya iki makinede de bulunur
gale-speed server --bind 0.0.0.0 --key-file gale.key
gale-speed client 192.168.1.20 --key-file gale.key
```

Windows'ta program dosyanın izinlerini denetlemez. Anahtar dosyasını kullanıcı klasörünüzde tutabilir ya da erişimi kendinizle sınırlayabilirsiniz:

```powershell
icacls gale.key /inheritance:r /grant:r "${env:USERNAME}:F"
```

### Sunucuyu bulma

`gale-speed server --bind 0.0.0.0 --discoverable` ile açılan sunucuyu yerel ağda `gale-speed discover` bulur. Yayını yalnızca bu komut gönderir, sunucu da yalnızca `--discoverable` verilmişse yanıtlar. Güvenlik duvarında 5211 UDP portu da açık olmalıdır.

### Kayıtlar

```sh
gale-speed history                 # saklanan sonuçlar, numaralarıyla
gale-speed compare                 # son iki sonuç
gale-speed compare 3 eski.json     # numara veya dosya
gale-speed monitor 192.168.1.20 --csv hat.csv --every 600   # 10 dakikada bir kısa ölçüm
```

Hiçbir sonuç istenmeden saklanmaz. Saklananlar Linux'ta `~/.local/share/gale-speed` (veya `$XDG_DATA_HOME`), macOS'ta `~/Library/Application Support/gale-speed`, Windows'ta `%LOCALAPPDATA%\gale-speed` dizinindedir; yeri `GALE_SPEED_DATA_DIR` ile değiştirebilirsiniz. `monitor` her turu dosyaya ekler, başarısız turu da nedeniyle yazar ve devam eder.

### Kabuk tamamlama

```sh
eval "$(gale-speed completions bash)"   # ~/.bashrc, macOS'taki bash 3.2 ile de çalışır
source <(gale-speed completions zsh)    # ~/.zshrc, compinit'ten sonra
gale-speed completions fish > ~/.config/fish/completions/gale-speed.fish
```

## Değerlendirme

Not, yükün ortalama gecikmeye eklediği süreye göre verilir (yük altındaki ortalama eksi boştaki ortalama). İki yön ölçüldüyse kötü olan geçerlidir.

| Not | A+ | A | B | C | D | F |
| --- | --- | --- | --- | --- | --- | --- |
| Eklenen gecikme | 5 ms'den az | 30 ms'den az | 60 ms'den az | 200 ms'den az | 400 ms'den az | 400 ms ve üstü |

| Kullanım | Alma | Gönderme | Yük altında ortalama gecikme | Gecikme değişimi |
| --- | --- | --- | --- | --- |
| Görüntülü görüşme | en az 4 Mbit/s | en az 4 Mbit/s | en çok 150 ms | en çok 30 ms |
| Çevrimiçi oyun | en az 3 Mbit/s | en az 1 Mbit/s | en çok 80 ms | en çok 15 ms |
| 4K yayın izleme | en az 25 Mbit/s | - | - | - |

Bu eşikler programın kendi seçimidir, resmî bir ölçüt değildir. Ölçülmeyen değer tahmin edilmez, "unknown" yazılır. Değerlendirme yalnızca hattı dolduran testlerden, yani `--rate` ve `--buffer` verilmemiş TCP testlerinden yapılır; yük altında 5'ten az yanıt geldiyse not verilmez. Sonuç yalnızca ölçülen iki makine arasındaki hattı anlatır, internet bağlantısını değil.

## Nasıl çalışır

1. İstemci TCP ile bağlanır. Sunucu sürümü denetler ve rastgele bir sayı gönderir. İstemci isteğini (yön, süre, akış sayısı, sınırlar), kendi rastgele sayısını ve anahtar varsa kanıtını yollar. Sunucu sınırları kendisi de denetler, isteği kabul eder, sıraya alır ya da nedenini söyleyerek reddeder. Bu denetim bağlantısı testin sonuna kadar açık kalır.
2. **Boştaki gecikme** testten önce, denetim bağlantısında art arda gönderilen 20 küçük mesajın gidiş dönüş süresinden hesaplanır. Yük altında aynı ölçüm 100 milisaniyede bir yinelenir. "Variation" art arda iki ölçüm arasındaki ortalama farktır, "p95" ölçümlerin yüzde 95'inin altında kaldığı değerdir.
3. **TCP testinde** her akış sunucunun aynı portuna ayrı bir bağlantı açar ve test anahtarıyla kendini tanıtır. Alan taraf ilk bayttan başlayarak seçilen süre kadar sayar ve sonucunu bildirir. Özetteki hız her zaman alan tarafın ölçümüdür. `--bytes` ile son bayta kadar geçen süre alınır. Yeniden iletim sayısını ve RTT'yi gönderen tarafın işletim sistemi verir.
4. **UDP testinde** her akışın istemcide ayrı bir portu vardır, sunucu hepsini tek porttan yürütür. Test, her akışın ilk paketi sunucuya ulaşınca başlar. Her pakette test anahtarı, sıra numarası ve gönderme zamanı bulunur. Gönderen sonunda kaç paket yolladığını denetim bağlantısından bildirir, böylece sondaki kayıplar da sayılır.
5. Beklenen sıra numarasından küçük numarayla gelen paket "sırası bozulmuş" sayılır. Jitter, RFC 3550'deki yumuşatılmış tahmindir ve iki makinenin saatlerinin eşit olmasını gerektirmez. Paralel akışlarda özet, jitter değerlerinin ortalamasını gösterir.
6. **Anahtar** ağdan geçmez. İki taraf da iki rastgele sayı ve isteğin tamamı üzerinden HMAC-SHA-256 ile (RustCrypto `hmac`, `sha2`) kanıt üretir. Sunucu da anahtarı bildiğini kanıtlar; anahtar verilmiş istemci, anahtar istemeyen sunucuyla çalışmaz.
7. **Yol MTU'su** için bölünmesi yasaklanmış UDP paketleri gönderilir ve ulaşan en büyük boy ikili aramayla bulunur. Her boy üç kez denenir. Ölçüm istemciden sunucuya doğrudur.

Sunucu aynı anda tek test yapar, çünkü ayrı testler birbirinin sonucunu bozar. Diğer istemciler geliş sırasına göre bekler ve sıradaki yerlerini görür. En çok 16 istemci bekleyebilir; süre dolarsa veya sıra doluysa "busy" yanıtı gelir. Bir yönde 5 saniye boyunca en az 1 KB veri akmazsa test sonlandırılır ve yer boşalır; böylece askıya alınan veya tek tek bayt gönderen istemci sunucuyu tutamaz. Yavaş UDP testlerinde bu süreye üç paketlik zaman eklenir. Yalnızca indirme yapan UDP testinde istemcinin gecikme mesajları izlenir.

İstemci ve sunucu aynı protokol sürümünü kullanmalıdır. 0.3.0 ile protokol 3'e geçti; eski sürümlerle karşılaşınca iki taraf da sürümlerin farklı olduğunu söyler.

Kod düzeni: `cli` argümanlar, `settings` sınırlar, `protocol` mesaj biçimleri, `handshake` ve `key` anahtar kanıtı, `connection` süre sınırlı okuma ve yazma, `tcp` ve `udp` veri akışı, `flow` bir yönün ortak durumu, `session` testin iki taraftaki ortak döngüsü, `latency` gecikme, `mtu` yol MTU'su, `progress` ara ölçümler, `display` ve `screen` gösterim, `assessment` değerlendirme, `report` ve `json` çıktı, `storage`, `history` ve `monitor` kayıtlar, `discovery` sunucu bulma, `completions` tamamlama, `server` ve `client` iki rol, `platform` işletim sistemi farkları.

### Bağımlılıklar

- `hmac`, `sha2`, `getrandom`: anahtar kanıtı ve rastgele sayılar. `ratatui`: canlı ekran. `serde_json`: saklanan sonuçları okuma. `socket2`: soket tamponları. `rustix` (Linux) ve `nix` (macOS) ve `windows-sys` (Windows): paket bölünmesini yasaklama.
- `tcp-info-analogs`: yeniden iletim sayısı ve RTT. Yeni ve az kullanılan bir paket olduğu için ilgili kaynağı okundu ve sürümü sabitlendi (`=0.1.0`). Bağımsız denetimden geçmiş değildir.

## Sınırlar

- **macOS'ta yalnızca loopback üzerinde denendi** (macOS 27.3, Apple M4; aşağıda [macOS denemesi](#macos-denemesi)). Orada denenmeyenler: gerçek bir ağ arayüzü, `ENOBUFS` davranışı (dolu gönderme kuyruğu, loopback'te hiç görülmedi), `discover` ile gerçek yayın, macOS güvenlik duvarı, Terminal.app penceresinde canlı ekran (yalnızca sözde terminalde denendi), fish tamamlama. Mac paketinin Intel bölümü Rosetta ile denendi, gerçek bir Intel Mac'te denenmedi.
- **Windows'ta elle kullanılmadı**, testler GitHub'ın Windows Server 2022 makinesinde yalnızca loopback üzerinde koşar. Orada canlı ekran, gerçek bir ağ, `discover` ile gerçek yayın ve hız doğruluğu denenmedi. `--key-file` dosyasının izinleri denetlenmez, PowerShell için tamamlama betiği yoktur. Windows yeniden gönderilen paketleri saymaz; gönderen taraf Windows ise sonuçta "retransmissions not counted", JSON'da `null` yazar. Windows Güvenlik Duvarı sunucuya gelen bağlantılar için izin isteyebilir.
- macOS RTT'yi tam milisaniye olarak verir; "Sender's system" satırındaki RTT kısa hatlarda bu yüzden kabadır. "Latency" satırlarını programın kendisi ölçer, bu sınır onları etkilemez.
- macOS ve Windows'ta `127.0.0.1` dinleyen bir sunucu varken aynı portta `--bind 0.0.0.0` ile ikinci bir sunucu hata vermeden açılabilir; aynı makinedeki istemciler o zaman `127.0.0.1` dinleyene bağlanır. Aynı adresin ikinci kez açılması reddedilir.
- İki ayrı makine, Wi-Fi ve NAT ile denenmedi. IPv6 yalnızca loopback (`::1`) üzerinde sınandı; `fe80::` gibi arayüze bağlı adresler denenmedi.
- Doğruluk tek makinede, Linux ağ ad alanlarıyla ölçüldü (aşağıda). `tc netem` ortamda olmadığı için kullanılamadı.
- Şifreleme yoktur. Anahtar yalnızca kimin test başlatabileceğini belirler; hattı dinleyen biri test trafiğini, isteği ve sonuçları görür, araya giren biri kabul edilmiş testi bozabilir. Anahtar verilmezse `0.0.0.0` dinleyen sunucuya erişebilen herkes test başlatabilir.
- `discover` yalnızca IPv4 yayını kullanır ve yayının ulaştığı ağla sınırlıdır. Çok arayüzlü makinede yayın sistemin seçtiği arayüzden çıkar; `--address` ile başka bir ağın yayın adresini verebilirsiniz. Yanıtlar kimlik kanıtı içermez. Tek bir LAN adresini dinleyen sunucu bulunamaz, çünkü yayın o sokete ulaşmaz.
- TCP'nin ilk saniyelerdeki yavaş başlangıcı ölçüme dahildir. Gecikmesi yüksek hatlarda `--omit 2` gibi bir değerle dışarıda bırakabilirsiniz.
- Kuralına uygun veri akıtan kötü niyetli bir istemci, sunucunun tek test yerini en çok 6 dakika (300 saniye test, 60 saniye sayılmayan süre) tutabilir ve bunu yineleyebilir; süreyi `--max-duration` ile kısaltabilir, erişimi anahtarla sınırlayabilirsiniz. Boşta kalma sınırı yalnızca takılan veya çok yavaş davranan istemciye karşı korur.
- 5 saniyeden uzun süren tam bir kesinti kayıp olarak raporlanmaz, testi sonlandırır. Yalnızca gönderme yapan UDP istemcisi bunu test sırasında fark etmez; bağlantı kapanmadan yanıt vermeyi bırakan bir sunucuda test süresinin bitiminden 10 saniye sonra hatayla çıkar.
- Gecikme TCP üzerinden ölçülür. Kayıplı hatta yeniden gönderme süresi de sonuca girer, işlemci doluysa programın kendi beklemesi de eklenir.
- Sunucunun logunu okuyan taraf takılırsa testler beklemez, sığmayan log satırları atılır.
- `--buffer` için işletim sistemi kendi üst sınırını uyarmadan uygulayabilir (Linux'ta `net.core.rmem_max` ve `wmem_max`, macOS'ta `kern.ipc.maxsockbuf`).
- Yeniden iletim sayısı gönderenin son yazışına kadar olanı kapsar, sondaki kuyrukta kalanı içermez.
- `--bytes` ile küçük miktarlarda TCP'nin yavaş başlangıcı ağır basar; hız ve ondan çıkan uygunluk gerçekte olduğundan kötü görünür. İlk parça saati başlatır ve hıza katılmaz.
- Ara satırlar akışların toplamını gösterir, akış başına değerler özettedir.
- Canlı ekranda dışarıdan `kill` ile sonlandırılan program terminali eski durumuna getiremez; `reset` komutu düzeltir.
- `monitor` bilgisayar uyurken ölçüm yapmaz. `history` sonuç silmez; istenmeyen dosyalar dizinden silinebilir.
- Ara satırlar istemcide görünür. Gönderme yönünde işletim sistemine teslim edilen veriyi gösterir, bu yüzden özetten biraz farklı olabilir. UDP ara satırlarında yalnızca hız vardır, kayıp özettedir.
- UDP hızı yalnızca UDP yükünü sayar, IP ve UDP başlıkları dahil değildir. Alma tamponu işletim sisteminin varsayılanıdır; yüksek hedef hızlarda görülen kayıp ağdan değil alıcı makineden kaynaklanabilir.
- UDP yalnızca tam paket gönderir. Çok düşük hızda ve kısa testte gerçekleşen hız bu yüzden hedefin altında kalabilir. Hedef, süre boyunca tek pakete bile yetmiyorsa her akış yine de bir paket gönderir ve hedef aşılır.
- 8192 sıra numarasından daha geç gelen paket kayıp sayılır. Testin son paketinden sonra hat yarım saniye sessiz kalınca ölçüm biter, daha sonra gelenler de kayıp sayılır.
- UDP testinde istemcinin TCP ve UDP trafiği sunucuya aynı IP adresinden ulaşmalıdır.

## Doğruluk denemesi

Bilinen sınırları olan yapay hatlarda alınan sonuçlar:

| Hat | Beklenen | Ölçülen |
| --- | --- | --- |
| 100 Mbit/s sınır (`tc tbf`), TCP | başlıklar düşünce yaklaşık 95 Mbit/s | 95,6 gönderme, 95,3 alma |
| Aynı hat, `--direction both --parallel 4` | yön başına en çok yaklaşık 95 Mbit/s | 92,2 gönderme, 91,8 alma |
| Aynı hat, UDP 50 Mbit/s | 50 Mbit/s, kayıp yok | 50,0 Mbit/s, kayıp yok |
| Aynı hat, TCP `--rate 20M --parallel 3` | yön başına 20 Mbit/s | 19,96 ve 19,95 Mbit/s |
| Aynı hat, `--bytes 30M` | yaklaşık 2,5 s | 2,51 s |
| Her yönde 20 ms gecikme | 40 ms gidiş dönüş | boşta ortalama 40,7 ms, 5 Mbit/s UDP altında 40,5 ms |
| Her 50 UDP paketinden biri atılıyor | %2 kayıp | %1,97 ve %2,02 (4 paralel akışla %1,99) |
| 40 ms gidiş dönüş, `--buffer 32K` | tur başına yaklaşık bir tampon, 6-7 Mbit/s | 7,57 Mbit/s |
| Yönlendiricinin arkasında MTU'su 1400 olan hat | 1400 bayt | 1400 bayt, ICMP yanıtı engellenince de aynı |

Gecikme ve kayıp, iki TUN aygıtı arasında paketleri bekleten küçük bir betikle üretildi.

### macOS denemesi

macOS 27.3, Apple M4 üzerinde, yalnızca `127.0.0.1` ve `::1` ile yapıldı. Makine o sırada başka işlerle çok yoğundu; bu yüzden buradan bir hız değeri çıkarılmaz, yalnızca sayımlar karşılaştırıldı. İstemci ile sunucunun arasına, geçen baytları ve paketleri kendisi sayan ayrı bir küçük program kondu.

| Deneme | Bağımsız sayım | gale-speed |
| --- | --- | --- |
| TCP `--bytes 200M --parallel 3`, iki yön | 200.000.000 bayt (göndermede ayrıca 57 bayt tanıtım mesajı) | 200.000.000 bayt |
| 2 saniyelik TCP, `netstat -ib` ile `lo0` | başlıklar ve diğer trafikle birlikte %0,4-0,6 fazlası | sayılan yük |
| UDP `--rate 10M`, 2 akış, iki yön | yön başına 2082 paket | 2082 paket, kayıp yok |
| Her 50 UDP paketinden biri atılıyor | 40 paket atıldı | 40 kayıp |
| Her 100 paketten biri geciktiriliyor ya da yineleniyor | 22 paket | 22 sıra bozulması ya da 22 yinelenen |
| `mtu`, `lo0` arayüzü | 16384 bayt | 16384 bayt |

Her ikinci paketi 5 ms bekleten aracıyla jitter 5,9-6,1 ms ölçüldü; yoğun makinede bekletme süresinin kendisi de uzadığı için bu yalnızca kaba bir karşılaştırmadır. Yüksek UDP hedeflerinde (1 Gbit/s ve üstü) alıcı makinenin yetişememesinden kaynaklanan kayıp görüldü. `Ctrl-C`, `SIGTERM`, yarıda kapanan veya askıya alınan sunucu, dolu port, canlı ekrandan `q`, `Esc` ve `Ctrl-C` ile çıkış, anahtar, `ping`, `monitor`, `history`, `compare`, loopback'te `discover`, bash 3.2 ve zsh tamamlama betiklerinin yüklenmesi de denendi.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Testler yalnızca loopback üzerinde ve boş portlarla çalışır. Canlı ekran testlerde bellekteki bir terminale çizilir; gerçek bir sözde terminalde elle de denendi. `discover` yayını iki ağ ad alanı arasında, tamamlama betikleri bash, zsh ve fish içinde elle denendi.

`packaging/package.sh` release programını lisanslarıyla birlikte `dist/` altında paketler. Sürümler arasındaki değişiklikler [CHANGELOG.md](CHANGELOG.md), yayın adımları [docs/YAYIN.md](docs/YAYIN.md) dosyasındadır. Güvenlik sorunlarını [SECURITY.md](SECURITY.md) dosyasındaki yolla bildirebilirsiniz.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki açık kaynak kütüphanelerin lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.
