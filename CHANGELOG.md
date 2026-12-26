# Değişiklikler

## 0.4.0

- Lisans MIT yerine Apache-2.0
- Windows için kurulum programı, Debian ve Ubuntu için `.deb` paketi
- Mac paketi Intel işlemcili Mac'lerde de çalışır
- Windows (x86_64) paketi
- Homebrew ve Scoop ile kurulum
- macOS'ta `mtu` artık 9216 baytlık varsayılan gönderme tamponuna takılmaz, arayüzün gerçek değerini bulur.
- `--buffer 4K`, yardımda yazdığı gibi kabul edilir.
- `--port 0` hem TCP hem UDP için boş olan bir port seçer.

## 0.3.0

Protokol 3. Eski sürümlerle birlikte çalışmaz, iki taraf da sürümlerin farklı olduğunu söyler.

- Canlı terminal ekranı: büyük hız değeri, yön başına grafik ve gecikme. `--plain` ile düz satırlar.
- Yük altındaki gecikme artışına göre not ve kullanım uygunluğu.
- Paylaşılan anahtarla erişim (`--key-file` veya `GALE_SPEED_KEY`).
- Sunucuda sıra bilgisi, `--max-wait` ve `--max-duration`. Sırada bekleme varsayılanı 3 saniyeden 60 saniyeye çıktı.
- TCP için `--rate`, `--buffer` ve `--bytes`; yeniden iletim sayısı ve RTT.
- UDP'de paralel akış.
- Yeni komutlar: `ping`, `mtu`, `discover`, `monitor`, `history`, `compare`, `completions`.
- `--save` ile sonuç saklama, `--duration` ile aynı anlamda `--time`.

## 0.2.0

Protokol 2.

- `--parallel` ile paralel TCP akışları, `--direction both` ile aynı anda iki yön.
- Boşta ve yük altında gecikme ölçümü.
- `--omit` ile ilk saniyeleri saymama, `--json` çıktısı.

## 0.1.0

- TCP hızı iki yönde, UDP'de kayıp, sıra bozulması, yinelenen paket ve jitter.
