<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Gale Speed logosu">

<h1>Gale Speed</h1>

İki makineniz arasındaki ağı ölçer: TCP ve UDP hızı, kayıp, jitter ve hat doluyken gecikmenin ne kadar arttığı.

[Web sitesi](https://gale-speed.nafru.com/) | [İndirme](https://github.com/0furkancolak/gale-speed/releases/latest) | [Destek](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Son sürüm](https://img.shields.io/github/v/release/0furkancolak/gale-speed)](https://github.com/0furkancolak/gale-speed/releases/latest)
[![CI durumu](https://github.com/0furkancolak/gale-speed/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/gale-speed/actions/workflows/ci.yml)
[![Lisans: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

![Gale Speed'in terminal çıktısı: saniyelik satırlarla TCP gönderme ve alma, özet, hat boşken ve doluyken gecikme](docs/ekran.png)

## Neden

Sunucunuza dosya kopyalamak yavaştır ya da biri dosya yüklemeye başlayınca görüşmeler takılır. İnternet hız testi başkasının sunucusuna giden hattı ölçer, kendi iki makineniz arasındaki ağ hakkında bir şey söylemez.

Gale Speed iki makinede de çalışır, biri sunucu, diğeri istemci olur. Küçük bir iperf3 gibidir. Hızın yanında, hat doluyken gecikmenin ne kadar arttığını da ölçer ve aradaki farka A+ ile başlayan bir not verir.

## Özellikler

- **İki yönde TCP:** saniyelik hız, özet, yeniden iletim ve gidiş dönüş süresi.
- **Seçilen hızda UDP:** kayıp, sıra bozulması, yinelenen paket ve jitter.
- **Hat boşken ve doluyken gecikme.** Not verir, görüntülü görüşme, çevrimiçi oyun ve 4K yayın için uygunluğu yazar.
- **Canlı terminal ekranı.** Çıktı terminal değilse düz satırlar yazılır, istenirse tek bir JSON belgesi alınır.
- **Zaman içinde kayıt:** `monitor` belirli aralıklarla ölçüp CSV dosyasına ekler, `history` ve `compare` saklanan sonuçları gösterir.
- **Küçük yardımcılar:** yalnızca gecikme için `ping`, yoldaki en büyük paket için `mtu`, yerel ağdaki sunucuları bulmak için `discover`.
- **Kendi makinelerinizde kalır.** Dış servis yoktur, sunucuyu kimin kullanabileceği paylaşılan bir anahtarla sınırlanabilir.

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

**Kurulum dosyaları ve arşivler** [son sürümün sayfasındadır](https://github.com/0furkancolak/gale-speed/releases/latest):

| Sistem | Dosya |
| --- | --- |
| Windows (x86_64) | `-setup.exe` |
| Debian ve Ubuntu (x86_64) | `.deb` |
| Diğer Linux sistemleri (x86_64, glibc 2.35 veya yenisi) | `.tar.gz` |

Mac paketi imzalı ve Apple onaylıdır. Windows dosyaları imzasızdır, elle indirilen dosya açılırken Windows uyarır. İndirilen dosyayı aynı sayfadaki `SHA256SUMS` ile karşılaştırabilirsiniz.

Programın iki makinede de kurulu olması ve iki sürümün aynı protokolü konuşması gerekir.

**Kaynaktan**, Rust (1.97 ile derlenip denendi) ile:

```sh
git clone https://github.com/0furkancolak/gale-speed
cd gale-speed
cargo install --locked --path .
```

## Hızlı başlangıç

Birinci makinede sunucu açılır. `--bind` yazılmazsa sunucuya yalnızca o makineden ulaşılır. Güvenlik duvarında 5210 portu TCP ve UDP için açık olmalıdır:

```sh
gale-speed server --bind 0.0.0.0
```

İkinci makineden, birincinin adresiyle ölçüm yapabilirsiniz:

```sh
gale-speed client 192.168.1.20                         # TCP, önce gönderir sonra alır
gale-speed client 192.168.1.20 --udp --rate 50M        # UDP ile kayıp ve jitter
gale-speed ping 192.168.1.20                           # yalnızca gecikme
gale-speed client 192.168.1.20 --save                  # sonucu sonrası için saklar
gale-speed compare                                     # saklanan son iki sonucu karşılaştırır
```

Canlı ekran `q` ile kapanır. Sunucuyu yalnızca kendi istemcilerinize açmak için iki makinede de bulunan bir anahtar dosyası kullanabilirsiniz:

```sh
(umask 077; openssl rand -hex 32 > gale.key)
gale-speed server --bind 0.0.0.0 --key-file gale.key
gale-speed client 192.168.1.20 --key-file gale.key
```

## Sınırlar

- **Hiçbir şey şifrelenmez.** Anahtar yalnızca kimin test başlatabileceğini belirler. Anahtar yoksa sunucuya ulaşabilen herkes test başlatabilir.
- **İki ayrı makine arasında, Wi-Fi'da ve NAT arkasında henüz denenmedi.** Doğruluğu tek bir Linux makinesinde, hızı, gecikmesi ve kaybı bilinen yapay hatlarda ölçüldü.
- macOS ve Windows'ta yalnızca loopback üzerinde çalıştırıldı. Windows'ta elle kullanılmadı ve orada anahtar dosyasını kimin okuyabildiği denetlenmez. Mac paketinin Intel bölümü yalnızca Rosetta ile açılıp sürümüne bakılarak denendi, gerçek bir Intel Mac'te kullanılmadı.
- Sonuç iki makine arasındaki hattı anlatır, internet bağlantınızı değil.
- Not eşikleri programın kendi seçimidir, bir standart değildir.
- Yüksek UDP hızlarında kayıp ağdan değil, alıcı makineden kaynaklanabilir.
- Sunucu aynı anda tek test yapar, diğer istemciler sırada bekler.
- `discover` yalnızca yerel IPv4 ağında çalışır.

Ayrıntılar [tam listede](docs/usage.tr.md#sınırlar) ve [doğruluk denemesindedir](docs/usage.tr.md#doğruluk-denemesi).

## Belgeler

- [Kullanım kılavuzu](docs/usage.tr.md): bütün seçenekler, notlar, ölçümün işleyişi ve doğruluğunun nasıl sınandığı
- [CHANGELOG.md](CHANGELOG.md): sürümlerdeki değişiklikler

## Katkı

Hataları ve eksik bulduklarınızı [issue](https://github.com/0furkancolak/gale-speed/issues) olarak yazabilirsiniz. Pull request göndermeden önce testleri çalıştırabilirsiniz:

```sh
cargo test
```

Güvenlik açıkları herkese açık issue olarak yazılmamalıdır, özel bildirim yolu [SECURITY.md](SECURITY.md) dosyasındadır. Diğer konular için [Nafru iletişim sayfasını](https://nafru.com/tr/iletisim) kullanabilirsiniz.

## Destek

Gale Speed ücretsizdir ve destek olsanız da olmasanız da bütün özellikleri ücretsiz kalır. İşinize yarıyorsa çalışmayı [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destekleyebilirsiniz.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki kitaplıkların lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.
