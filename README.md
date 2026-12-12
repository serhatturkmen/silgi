<p align="center">
  <img src="assets/silgi-256.png" width="96" alt="Silgi">
</p>

<h1 align="center">Silgi</h1>

<p align="center"><b>Türkçe</b> · <a href="README.en.md">English</a></p>

<p align="center">
  Hafif, reklamsız ve açık kaynak Windows program kaldırıcı.<br>
  Rust + <a href="https://slint.dev">Slint</a> ile yazıldı. Tek exe, kurulum gerektirmez.
</p>

<p align="center">
  <img src="docs/ekran-koyu.png" width="760" alt="Silgi ekran görüntüsü">
</p>

---

## Neden?

Popüler kaldırıcıların çoğu ücretli sürüm reklamı yapıyor, özellikleri kısıtlıyor, kurulumda başka yazılımlar önermeye çalışıyor ve sık sık açılır pencere gösteriyor. Silgi bunların hiçbirini yapmaz:

- **Ücretli sürüm yok.** Her özellik herkese açık.
- **Reklam ve paket yazılım yok.** Kurulumda ya da güncellemede başka bir şey önerilmez.
- **Telemetri yok.** Uygulama internete bağlanmaz.
- **Korkutma yok.** "PC'nizde 47 sorun var" gibi mesajlar yoktur.

## Özellikler

- Kurulu programları listeleme (HKLM, HKCU, 32 ve 64 bit kayıtlar), simge, boyut ve kurulum tarihiyle
- Microsoft Store uygulamalarını listeleme ve kaldırma
- Arama ve ada, boyuta ya da tarihe göre sıralama
- Tek tek ya da **toplu kaldırma**
- Destekleyen programlarda **sessiz kaldırma** (MSI ve `QuietUninstallString`)
- Kaldırmadan sonra **kalıntı tarama**: Program Files, ProgramData, AppData klasörleri, başlat menüsü ve masaüstü kısayolları, kayıt defteri anahtarları
- **Zorla kaldırma**: kaldırıcısı bozuk ya da eksik programlar için
- İsteğe bağlı **geri yükleme noktası** oluşturma
- Koyu ve açık tema
- Türkçe ve İngilizce arayüz (Windows diline göre seçilir, Ayarlar'dan değiştirilebilir)

## Güvenlik

Kaldırıcı yanlış bir şeyi silerse başka bir programı bozabilir. Silgi bu yüzden temkinlidir:

- Hiçbir kalıntı **onayın olmadan silinmez**. Bulunan her şey listelenir, sen seçersin.
- Emin olunmayan eşleşmeler "Emin değil" diye işaretlenir ve **varsayılan olarak seçili gelmez**.
- Dosya ve klasörler kalıcı olarak silinmez, **Çöp Kutusu'na taşınır**.
- Kayıt anahtarları silinmeden önce `%LOCALAPPDATA%\Silgi\yedekler` klasörüne **.reg olarak yedeklenir**. Çift tıklayarak geri yükleyebilirsin.
- Windows klasörü, Program Files kökü, kullanıcı profili kökleri, `Microsoft`, `Common Files` gibi konumlar ve anahtarlar **kod seviyesinde korunur**, asla silinmez.
- Kaldırıcı çalıştıktan sonra program hâlâ kuruluysa (örneğin kaldırmayı iptal ettiysen) kalıntı taraması yapılmaz.

## İndirme

[Releases](https://github.com/serhatturkmen/silgi/releases/latest) sayfasından `silgi-vX.Y.Z-portable.exe` dosyasını indir ve çalıştır.

- **Taşınabilir (portable):** Kurulum gerekmez. Tek exe dosyasıdır, USB bellekten de çalışır.
- Programları kaldırabilmek için yönetici izni ister.
- Ayarlar ve kayıt yedekleri `%LOCALAPPDATA%\Silgi` klasöründe tutulur. Uygulamayı bırakmak için exe'yi ve bu klasörü silmen yeterli.

> İmzasız exe dosyalarında Windows SmartScreen uyarı verebilir. "Ek bilgi > Yine de çalıştır" ile açabilirsin. Kaynak kodu açık olduğu için istersen kendin de derleyebilirsin.

## Derleme

[Rust](https://rustup.rs) kurulu olmalı.

```powershell
git clone https://github.com/serhatturkmen/silgi
cd silgi
cargo build --release
# çıktı: target\release\silgi.exe
```

Windows dışında derlenirse uygulama örnek verilerle **demo modunda** açılır. Bu, arayüz geliştirmek için kullanışlıdır. Hiçbir şey silinmez.

Testler:

```bash
cargo test
```

## Proje yapısı

```
src/
  main.rs            arayüz bağlantıları ve kaldırma akışı
  model.rs           veri tipleri, biçimlendirme, eşleştirme ve güvenlik kuralları (test edilebilir)
  leftovers.rs       dosya sistemi kalıntı taraması
  settings.rs        ayar dosyası
  platform/
    windows.rs       kayıt defteri, Store, kaldırıcılar, simgeler, Çöp Kutusu
    demo.rs          Windows dışı demo verileri
ui/
  app.slint          ana pencere
  widgets.slint      düğmeler, onay kutuları, arama kutusu…
  theme.slint        renkler ve simgeler
```

## Yol haritası

- [ ] Sağ tık menüsüne "Silgi ile kaldır" ekleme
- [ ] Kurulum izleme (kurulum öncesi ve sonrası anlık görüntü karşılaştırması)
- [ ] Tarayıcı eklentilerini listeleme ve kaldırma (Chrome, Edge, Firefox)
- [ ] Windows güncellemelerini listeleme ve kaldırma
- [ ] winget ile program güncellemelerini gösterme
- [ ] Kaldırma geçmişi

## Katkı

Hata bildirimleri ve pull request'ler memnuniyetle karşılanır. Kalıntı eşleştirme kurallarını değiştiriyorsan `src/model.rs` içindeki testleri de güncelle.

## Lisans

[MIT](LICENSE). Simgeler [Lucide](https://lucide.dev) tarzında çizilmiştir (ISC).
