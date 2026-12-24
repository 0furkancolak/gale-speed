# gale-speed

İki makine arasındaki ağın hızını ve kaybını ölçen küçük bir komut satırı programı (küçük iperf3).

- **TCP:** her iki yönde hız, saniyelik ara satırlar ve özet.
- **UDP:** belirlenen hedef hızda kayıp, sıra bozulması, yinelenen paket ve jitter.

## Çalıştırma

Rust 1.97 ile derlenip denendi (daha eski sürümler denenmedi). Standart kütüphane dışında bağımlılık yoktur.

```sh
cargo install --path .
```

Bu komut `gale-speed`'i `~/.cargo/bin` dizinine kurar; dizin `PATH` içinde olmalıdır. Kurmadan denemek için `cargo build --release` sonrasında `./target/release/gale-speed` yolunu kullanabilirsiniz.

Bir makinede sunucu açılır. Varsayılan adres `127.0.0.1` olduğu için başka makinelerden erişim ayrıca belirtilir:

```sh
gale-speed server --bind 0.0.0.0
```

Diğer makineden ölçüm yapabilirsiniz (`192.168.1.20` örnek bir adrestir):

```sh
gale-speed client 192.168.1.20                              # TCP, önce gönderme sonra alma
gale-speed client 192.168.1.20 --direction download         # yalnızca sunucudan istemciye
gale-speed client 192.168.1.20 --udp --rate 50M --duration 5
```

Aynı makinede (loopback) alınmış gerçek bir çıktı:

```text
TCP upload with 127.0.0.1:5333, 3 s
     0.0 -   1.0 s      3.01 GB   24.05 Gbit/s
     1.0 -   2.0 s      3.83 GB   30.67 Gbit/s
     2.0 -   3.0 s      3.55 GB   28.44 Gbit/s
  Summary: 10.40 GB received in 3.00 s, 27.72 Gbit/s
TCP download with 127.0.0.1:5333, 3 s
     0.0 -   1.0 s      4.04 GB   32.36 Gbit/s
     1.0 -   2.0 s      2.96 GB   23.71 Gbit/s
     2.0 -   3.0 s      3.50 GB   27.98 Gbit/s
  Summary: 10.51 GB received in 3.00 s, 28.01 Gbit/s
UDP upload with 127.0.0.1:5333, 2 s, target 50.00 Mbit/s, 1200 byte packets
     0.0 -   1.0 s      6.25 MB   50.01 Mbit/s
     1.0 -   2.0 s      6.25 MB   49.99 Mbit/s
  Summary: 50.00 Mbit/s sent, 50.00 Mbit/s received
  Lost 0 of 10416 packets (0.00%)
  Reordered 0, duplicates 0, jitter 0.001 ms
```

| Seçenek | Anlamı | Varsayılan |
| --- | --- | --- |
| `server --bind` | dinlenecek adres | `127.0.0.1` |
| `--port` | TCP ve UDP portu (sunucuda `0`: boş port seçilir) | `5210` |
| `client --direction` | `upload`, `download` veya `both` | `both` |
| `client --duration` | her testin süresi, 1-300 saniye | `10` |
| `client --udp` | TCP yerine UDP ölçümü | kapalı |
| `client --rate` | UDP hedef hızı, 10K-10G bit/s, tam sayı (1,5M yerine `1500K`; `K`, `M`, `G` ondalıktır) | `10M` |
| `client --payload` | UDP yük boyutu, 64-8972 bayt | `1200` |

Çıkış kodu başarıda `0`, çalışma hatasında `1`, yanlış argümanda `2` olur. Sunucu `Ctrl-C` ile kapatılır. Güvenlik duvarında seçilen portun hem TCP hem UDP için açık olması gerekir.

Sürümü `gale-speed --version` ile görebilirsiniz. Sunucu her testi standart hataya UTC zamanıyla yazar.

## Nasıl çalışır

1. İstemci TCP ile bağlanır ve sabit boyutlu bir istek gönderir: sürüm, yön, süre, UDP ise hız ve paket boyutu. Sunucu sınırları kendisi de denetler, isteği kabul eder ya da nedenini söyleyerek reddeder.
2. **TCP testi** aynı bağlantıdan akar. Gönderen taraf süre boyunca yazar, alan taraf ilk bayttan başlayarak aynı süre kadar sayar ve sonucunu geri gönderir. Özetteki hız her zaman alan tarafın ölçümüdür.
3. **UDP testinde** TCP bağlantısı denetim için açık kalır. İstemcinin ilk UDP paketi sunucuya ulaşınca test başlar. Her pakette test anahtarı, sıra numarası ve gönderme zamanı bulunur. Gönderen sonunda kaç paket yolladığını TCP üzerinden bildirir, böylece sondaki kayıplar da sayılır.
4. Beklenen sıra numarasından küçük numarayla gelen paket "sırası bozulmuş" sayılır. Jitter, RFC 3550'deki yumuşatılmış tahmindir ve iki makinenin saatlerinin eşit olmasını gerektirmez.

Sunucu aynı anda tek test yapar, çünkü paralel testler birbirinin sonucunu bozar. Sıradaki istemci 3 saniye bekletilir, yer açılmazsa "busy" yanıtını alır. El sıkışma, ilk veri, test süresi ve rapor için ayrı zaman sınırları vardır. Bozuk veri gönderen, susan veya yarıda ayrılan istemcinin oturumu kapatılır, sunucu çalışmaya devam eder.

Kod düzeni: `cli` argümanlar, `settings` sınırlar, `protocol` mesaj biçimleri, `connection` süre sınırlı okuma ve yazma, `tcp` ve `udp` ölçümler, `server` ve `client` iki rol, `platform` işletim sistemi farkları.

## Sınırlar

- **macOS'ta denenmedi.** Kod Linux'ta çalıştırıldı ve test edildi. `aarch64-apple-darwin` hedefi için yalnızca tür denetimi (`cargo check`) yapıldı. macOS'a özgü `ENOBUFS` davranışı (dolu gönderme kuyruğu) da gerçek makinede görülmedi.
- Gerçek çalıştırma tek makinede, loopback üzerinde yapıldı. İki ayrı makine, Wi-Fi, NAT ve IPv6 ile denenmedi. Kayıp ve sıra bozulması sayımı, elle hazırlanmış paket dizileriyle test edildi.
- Kimlik doğrulama ve şifreleme yoktur. `0.0.0.0` dinleyen sunucuya erişebilen herkes test başlatabilir; yalnızca güvendiğiniz ağda açmanız önerilir.
- TCP'nin ilk saniyelerdeki yavaş başlangıcı ölçüme dahildir. Gecikmesi yüksek hatlarda kısa testler gerçek hızdan düşük sonuç verebilir; daha uzun süre seçebilirsiniz.
- Takılan veya kötü niyetli bir istemci, sunucunun tek test yerini istediği süre boyunca (en çok 300 saniye) tutabilir. Bu sırada diğer istemciler "busy" yanıtını alır.
- Sunucunun logunu okuyan taraf takılırsa testler beklemez, sığmayan log satırları atılır.
- Tek TCP akışı kullanılır. Paralel akış, aynı anda iki yön, pencere boyutu ayarı, yeniden iletim sayısı ve JSON çıktısı yoktur.
- Ara satırlar istemcide görünür. Gönderme yönünde işletim sistemine teslim edilen veriyi gösterir, bu yüzden özetten biraz farklı olabilir. UDP ara satırlarında yalnızca hız vardır, kayıp özettedir.
- UDP hızı yalnızca UDP yükünü sayar, IP ve UDP başlıkları dahil değildir. Alma tamponu işletim sisteminin varsayılanıdır; yüksek hedef hızlarda görülen kayıp ağdan değil alıcı makineden kaynaklanabilir.
- UDP yalnızca tam paket gönderir. Çok düşük hızda ve kısa testte gerçekleşen hız bu yüzden hedefin altında kalabilir. Hedef, süre boyunca tek pakete bile yetmiyorsa yine de bir paket gönderilir ve hedef aşılır.
- 8192 sıra numarasından daha geç gelen paket kayıp sayılır. Testin son paketinden sonra hat yarım saniye sessiz kalınca ölçüm biter, daha sonra gelenler de kayıp sayılır.
- UDP testinde istemcinin TCP ve UDP trafiği sunucuya aynı IP adresinden ulaşmalıdır.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Testler yalnızca loopback üzerinde ve boş portlarla çalışır.
