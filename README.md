# gale-speed

İki makine arasındaki ağın hızını ve kaybını ölçen küçük bir komut satırı programı (küçük iperf3).

- **TCP:** her iki yönde hız, saniyelik ara satırlar ve özet.
- **UDP:** belirlenen hedef hızda kayıp, sıra bozulması, yinelenen paket ve jitter.
- **Gecikme:** hat boştayken ve yük altındayken gidiş dönüş süresi, ikisinin farkıyla birlikte.
- Paralel TCP akışları, aynı anda iki yön, ilk saniyeleri dışarıda bırakma ve JSON çıktısı.

## Çalıştırma

Rust 1.97 ile derlenip denendi (daha eski sürümler denenmedi). Program yalnızca standart kütüphaneyi kullanır; `serde_json` sadece testlerde JSON çıktısını denetler.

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
gale-speed client 192.168.1.20 --direction both --parallel 4  # aynı anda iki yön, yön başına 4 akış
gale-speed client 192.168.1.20 --omit 2 --json > sonuc.json   # ilk 2 saniye sayılmaz
gale-speed client 192.168.1.20 --udp --rate 50M --duration 5
```

Aynı makinede (loopback) alınmış gerçek bir çıktı:

```text
TCP upload and download at the same time with 127.0.0.1:5333, 2 s, 2 parallel streams
  upload     0.0 -   1.0 s      5.83 GB   46.34 Gbit/s
  download   0.0 -   1.0 s      6.01 GB   47.80 Gbit/s
  upload     1.0 -   2.0 s      5.63 GB   45.28 Gbit/s
  download   1.0 -   2.0 s      5.34 GB   42.97 Gbit/s
  Upload:
    Stream 1: 5.66 GB received in 2.00 s, 22.64 Gbit/s
    Stream 2: 5.79 GB received in 2.00 s, 23.16 Gbit/s
    Summary: 11.45 GB received in 2.00 s, 45.80 Gbit/s
  Download:
    Stream 1: 5.69 GB received in 2.00 s, 22.75 Gbit/s
    Stream 2: 5.66 GB received in 2.00 s, 22.65 Gbit/s
    Summary: 11.35 GB received in 2.00 s, 45.40 Gbit/s
  Latency idle:       min 0.03, average 0.04, p95 0.14, variation 0.01 ms (20 samples)
  Latency under load: min 0.02, average 0.06, p95 0.58, variation 0.08 ms (17 samples)
  Average latency added by the load: +0.02 ms
UDP upload with 127.0.0.1:5333, 2 s, target 50.00 Mbit/s, 1200 byte packets
     0.0 -   1.0 s      6.27 MB   50.00 Mbit/s
     1.0 -   2.0 s      6.22 MB   50.00 Mbit/s
  Summary: 50.00 Mbit/s sent, 50.00 Mbit/s received
  Lost 0 of 10416 packets (0.00%)
  Reordered 0, duplicates 0, jitter 0.005 ms
  Latency idle:       min 0.03, average 0.03, p95 0.04, variation 0.00 ms (20 samples)
  Latency under load: min 0.08, average 0.16, p95 0.45, variation 0.09 ms (16 samples)
  Average latency added by the load: +0.13 ms
```

| Seçenek | Anlamı | Varsayılan |
| --- | --- | --- |
| `server --bind` | dinlenecek adres | `127.0.0.1` |
| `--port` | TCP ve UDP portu (sunucuda `0`: boş port seçilir) | `5210` |
| `client --direction` | `each`: önce gönderme sonra alma, `upload`, `download`, `both`: aynı anda iki yön | `each` |
| `client --duration` | her testin ölçülen süresi, 1-300 saniye | `10` |
| `client --omit` | ölçümden önce akıtılan ama sayılmayan süre, 0-60 saniye | `0` |
| `client --parallel` | yön başına TCP akışı, 1-16 | `1` |
| `client --json` | metin yerine sonda tek bir JSON belgesi | kapalı |
| `client --udp` | TCP yerine UDP ölçümü | kapalı |
| `client --rate` | UDP hedef hızı, 10K-10G bit/s, tam sayı (1,5M yerine `1500K`; `K`, `M`, `G` ondalıktır) | `10M` |
| `client --payload` | UDP yük boyutu, 64-8972 bayt | `1200` |

Çıkış kodu başarıda `0`, çalışma hatasında `1`, yanlış argümanda `2` olur. Sunucu `Ctrl-C` ile kapatılır. Güvenlik duvarında seçilen portun hem TCP hem UDP için açık olması gerekir.

Sürümü `gale-speed --version` ile görebilirsiniz. Sunucu her testi standart hataya UTC zamanıyla yazar.

`--json` ile her test `tests` listesinde yer alır: `upload` ve `download` sonuçları (TCP'de `streams` ile akış başına), `latency.idle`, `latency.loaded` ve `intervals`. Test başarısız olursa belgede `error` alanı bulunur, çıkış kodu yine `1` olur.

IPv6 için sunucuyu `--bind ::` ile açıp istemciye IPv6 adresini köşeli ayraçsız yazabilirsiniz.

## Nasıl çalışır

1. İstemci TCP ile bağlanır ve sabit boyutlu bir istek gönderir: protokol sürümü, yön, süre, akış sayısı, UDP ise hız ve paket boyutu. Sunucu sınırları kendisi de denetler, isteği kabul eder ya da nedenini söyleyerek reddeder. Bu denetim bağlantısı testin sonuna kadar açık kalır.
2. **Boştaki gecikme** testten önce, denetim bağlantısında art arda gönderilen 20 küçük mesajın gidiş dönüş süresinden hesaplanır. Yük altında aynı ölçüm 100 milisaniyede bir yinelenir. "Variation" art arda iki ölçüm arasındaki ortalama farktır, "p95" ölçümlerin yüzde 95'inin altında kaldığı değerdir.
3. **TCP testinde** her akış sunucunun aynı portuna ayrı bir bağlantı açar ve test anahtarıyla kendini tanıtır. Alan taraf ilk bayttan başlayarak seçilen süre kadar sayar ve sonucunu bildirir. Özetteki hız her zaman alan tarafın ölçümüdür.
4. **UDP testi** istemcinin ilk UDP paketi sunucuya ulaşınca başlar. Her pakette test anahtarı, sıra numarası ve gönderme zamanı bulunur. Gönderen sonunda kaç paket yolladığını denetim bağlantısından bildirir, böylece sondaki kayıplar da sayılır.
5. Beklenen sıra numarasından küçük numarayla gelen paket "sırası bozulmuş" sayılır. Jitter, RFC 3550'deki yumuşatılmış tahmindir ve iki makinenin saatlerinin eşit olmasını gerektirmez.

Sunucu aynı anda tek test yapar, çünkü ayrı testler birbirinin sonucunu bozar. Sıradaki istemci 3 saniye bekletilir, yer açılmazsa "busy" yanıtını alır. Bir yönde 5 saniye boyunca en az 1 KB veri akmazsa test sonlandırılır ve yer boşalır; böylece askıya alınan veya tek tek bayt gönderen istemci sunucuyu tutamaz. Yavaş UDP testlerinde bu süreye üç paketlik zaman eklenir. Yalnızca indirme yapan UDP testinde istemcinin gecikme mesajları izlenir.

İstemci ve sunucu aynı protokol sürümünü kullanmalıdır. 0.2.0 ile protokol 2'ye geçti; 0.1.0 ile karşılaşınca iki taraf da sürümlerin farklı olduğunu söyler.

Kod düzeni: `cli` argümanlar, `settings` sınırlar, `protocol` mesaj biçimleri, `connection` süre sınırlı okuma ve yazma, `tcp` ve `udp` veri akışı, `flow` bir yönün ortak durumu, `session` testin iki taraftaki ortak döngüsü, `latency` gecikme, `progress` ara satırlar, `report` ve `json` çıktı, `server` ve `client` iki rol, `platform` işletim sistemi farkları.

## Sınırlar

- **macOS'ta denenmedi.** Kod Linux'ta çalıştırıldı ve test edildi. `aarch64-apple-darwin` hedefi için yalnızca tür denetimi (`cargo check`) yapıldı. macOS'a özgü `ENOBUFS` davranışı (dolu gönderme kuyruğu) da gerçek makinede görülmedi.
- İki ayrı makine, Wi-Fi ve NAT ile denenmedi. IPv6 yalnızca CI'da loopback (`::1`) üzerinde sınandı; `fe80::` gibi arayüze bağlı adresler denenmedi.
- Doğruluk tek makinede, Linux ağ ad alanlarıyla ölçüldü (aşağıda). `tc netem` ortamda olmadığı için kullanılamadı.
- Kimlik doğrulama ve şifreleme yoktur. `0.0.0.0` dinleyen sunucuya erişebilen herkes test başlatabilir; yalnızca güvendiğiniz ağda açmanız önerilir.
- TCP'nin ilk saniyelerdeki yavaş başlangıcı ölçüme dahildir. Gecikmesi yüksek hatlarda `--omit 2` gibi bir değerle dışarıda bırakabilirsiniz.
- Kuralına uygun veri akıtan kötü niyetli bir istemci, sunucunun tek test yerini en çok 6 dakika (300 saniye test, 60 saniye sayılmayan süre) tutabilir ve bunu yineleyebilir. Boşta kalma sınırı yalnızca takılan veya çok yavaş davranan istemciye karşı korur.
- 5 saniyeden uzun süren tam bir kesinti kayıp olarak raporlanmaz, testi sonlandırır.
- Gecikme TCP üzerinden ölçülür. Kayıplı hatta yeniden gönderme süresi de sonuca girer, işlemci doluysa programın kendi beklemesi de eklenir.
- Sunucunun logunu okuyan taraf takılırsa testler beklemez, sığmayan log satırları atılır.
- Paralel akış yalnızca TCP içindir. Pencere boyutu ayarı ve yeniden iletim sayısı yoktur. Ara satırlar akışların toplamını gösterir, akış başına değerler özettedir.
- Ara satırlar istemcide görünür. Gönderme yönünde işletim sistemine teslim edilen veriyi gösterir, bu yüzden özetten biraz farklı olabilir. UDP ara satırlarında yalnızca hız vardır, kayıp özettedir.
- UDP hızı yalnızca UDP yükünü sayar, IP ve UDP başlıkları dahil değildir. Alma tamponu işletim sisteminin varsayılanıdır; yüksek hedef hızlarda görülen kayıp ağdan değil alıcı makineden kaynaklanabilir.
- UDP yalnızca tam paket gönderir. Çok düşük hızda ve kısa testte gerçekleşen hız bu yüzden hedefin altında kalabilir. Hedef, süre boyunca tek pakete bile yetmiyorsa yine de bir paket gönderilir ve hedef aşılır.
- 8192 sıra numarasından daha geç gelen paket kayıp sayılır. Testin son paketinden sonra hat yarım saniye sessiz kalınca ölçüm biter, daha sonra gelenler de kayıp sayılır.
- UDP testinde istemcinin TCP ve UDP trafiği sunucuya aynı IP adresinden ulaşmalıdır.

## Doğruluk denemesi

Bilinen sınırları olan yapay hatlarda alınan sonuçlar:

| Hat | Beklenen | Ölçülen |
| --- | --- | --- |
| 100 Mbit/s sınır (`tc tbf`), TCP | başlıklar düşünce yaklaşık 95 Mbit/s | 95,6 gönderme, 95,3 alma |
| Aynı hat, `--direction both --parallel 4` | yön başına en çok yaklaşık 95 Mbit/s | 92,2 gönderme, 91,8 alma |
| Aynı hat, UDP 50 Mbit/s | 50 Mbit/s, kayıp yok | 50,0 Mbit/s, kayıp yok |
| Her yönde 20 ms gecikme | 40 ms gidiş dönüş | boşta ortalama 40,7 ms, 5 Mbit/s UDP altında 40,5 ms |
| Her 50 UDP paketinden biri atılıyor | %2 kayıp | %1,97 ve %2,02 |

Gecikme ve kayıp, iki TUN aygıtı arasında paketleri bekleten küçük bir betikle üretildi.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Testler yalnızca loopback üzerinde ve boş portlarla çalışır.
