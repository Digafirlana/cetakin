# cetakin.
<img src="icon.png" alt="Teks Alternatif" width="400">
Aplikasi desktop digital printing untuk menyusun pas foto di atas kertas, mengekspor PDF siap cetak, dan mengonversi dokumen (PDF, Word, gambar) dalam satu alur kerja.

Dibuat dengan **Rust + eframe/egui** (renderer glow/OpenGL). Berjalan di **Windows** dan **Linux**.

---

## Fitur

### 1. Cetak Foto
- Ukuran foto: **2×3, 3×4, 4×6**, 2R–6R, paspor, dan ukuran kustom.
- Mode **satuan**, **otomatis** (satu ukuran memenuhi halaman, semua foto diimpor
  dicetak dengan jumlah biji yang bisa diatur per foto), dan **manual** (paket
  campuran beberapa ukuran dalam satu lembar).
- Paket campuran bisa **diisi otomatis** mengikuti sisa kertas, ditambah cepat lewat
  tombol preset ukuran, dan tiap baris bisa diduplikat.
- Kertas A3/A4/A5, Letter, Legal, F4/Folio, kertas 4R/5R/6R, dan kustom.
- Orientasi potret, mendatar, atau otomatis.
- Margin gaya Word: **Normal, Sempit, Sedang, Lebar, Tanpa, Kustom**, plus
  ukuran cm langsung (semua sisi atau per sisi) dan pusatkan grid otomatis.
- Jarak antar foto, garis potong (bingkai / guillotine), footer nama studio.
- Rotasi per foto 0°/90°/180°/270°; pratinjau dan PDF mengikuti.
- Pratinjau halaman real-time dengan zoom, pan, dan panduan margin.
- Batch **satu halaman per foto** untuk mencetak banyak pelanggan sekaligus.
- Ekspor PDF 150/300/600 DPI dengan gambar ter-crop sesuai bingkai.
- Cetak langsung: Linux via `lp` (CUPS), Windows membuka PDF di penampil untuk Ctrl+P.
- Statistik lembar: jumlah foto, margin efektif, area terpakai, estimasi DPI minimum.

### 2. Cetak Polaroid
- Bingkai polaroid dengan pita teks di bawah. Ukuran luar bisa dipilih dari
  ukuran cetak standar: **2 × 3 cm**, **3 × 4 cm**, **4 × 6 cm**, **2R**,
  **3R**, **4R**, **5R**, **6R**, dan **Paspor**; atau bingkai film
  **Mini (54 × 86 mm)**, **Klasik (88 × 107 mm)**, **Wide (108 × 86 mm)**,
  serta ukuran kustom.
- Warna bingkai **putih, hitam, atau krem**, plus opsi foto **penuhi bingkai**
  atau **utuh tanpa potong**.
- Teks pita bawah per foto, dengan teks bawaan sebagai cadangan
  (mis. nama studio atau tanggal).
- Jumlah biji per foto bisa diatur; halaman otomatis mengikuti kapasitas kertas.
- Kertas A3/A4/A5, Letter, Legal, F4/Folio, 4R/5R/6R, dan kustom; orientasi
  potret, mendatar, atau otomatis.
- Ukuran margin bisa diatur langsung dalam cm (semua sisi) atau per sisi,
  jarak antar polaroid, pusatkan grid, dan garis potong (bingkai/guillotine)
  seperti lembar pas foto.
- Pratinjau real-time dengan zoom/pan, statistik kapasitas, dan estimasi DPI.
- Ekspor PDF 150/300/600 DPI dan cetak langsung.

### 3. Pemindai Dokumen
- **Koreksi perspektif** otomatis: foto dokumen miring dirapikan menjadi persegi.
- Deteksi tepi kertas otomatis, dengan **4 titik sudut yang bisa digeser** manual.
- **Pemutihan kertas** dan perataan pencahayaan, termasuk bayangan dan tint warna.
- Preset **Warna**, **Dokumen** (abu-abu tajam), dan **Hitam Putih**.
- Rotasi 90°, pratinjau hasil real-time, simpan **PNG/JPEG/PDF**.
- Hasil scan bisa langsung **ditambahkan ke Cetak Foto**.

### 4. Konversi
- **Gambar → PDF** (satu gambar per halaman).
- **PDF → PNG** (render 150/300/600 DPI, rentang halaman opsional).
- **PDF → Word** (teks yang bisa diedit + gambar halaman opsional).
- **Word → PDF** (LibreOffice; fallback renderer teks bawaan).
- **Combine menjadi PDF** — gabungkan gambar, PDF, dan Word/ODT (bisa campur) menjadi satu PDF sesuai urutan.
- **Konversi format gambar** — ubah JPG, PNG, BMP, GIF, atau TIFF menjadi **WebP** (lossless,
  transparansi dipertahankan), atau ke JPEG/PNG/BMP/TIFF sesuai pilihan. Ukuran bisa
  dipertahankan atau dibatasi lewat sisi terpanjang.
- **Kompres gambar** (resize sisi terpanjang, kualitas, JPEG/PNG/WebP).
- Daftar file drag & drop, folder output, progress non-blocking, hasil bisa langsung dibuka.

### 5. Alat & Diagnostik
- **Inspektur kualitas foto**: dimensi, ukuran file, estimasi DPI untuk 2×3/3×4/4×6 + rekomendasi.
- **Kalkulator kapasitas kertas**: grid & jumlah foto per lembar, tabel perbandingan cepat.
- **Daftar printer** dan cetak PDF terakhir.
- **Status komponen pendukung** (LibreOffice, Poppler, MuPDF, ImageMagick, CUPS).

### 6. Antarmuka
- **Dashboard modern**: latar putih dengan gradasi biru muda, sidebar kartu melayang, banner sambutan,
  kartu statistik, dan permukaan putih membulat dengan bayangan lembut.
- **Dua mode tampilan**: Terang dan Gelap mengikuti palet website cetakin (biru pulse) —
  pilih langsung di tab **Pengaturan → Mode Tampilan**. Pilihan tersimpan bersama
  preferensi dan langsung diterapkan tanpa perlu restart.
- **Dynamic Island** di tengah atas: progress job serta toast sukses/error/info.
- **Riwayat sesi**: hasil cetak, simpan PDF, konversi, dan pindai bisa dibuka kembali.
- **Notifikasi adaptif**: kapsul membulat penuh, warna lembut, aksen hijau/merah/biru sesuai status.
- Ringkas saat berjalan, membesar saat hover/klik; error tetap terbuka sampai ditutup.
- Animasi buka/tutup halus tanpa dependency tambahan.

### 7. Pengaturan
- **Mode tampilan** Terang / Gelap (palet website cetakin).
- Nama studio dan footer.
- Bawaan kertas, orientasi, ukuran foto, margin, DPI, auto-center, batch.
- Bawaan polaroid: preset bingkai, warna, teks, margin, dan DPI.
- Simpan/reset preferensi, lokasi file konfigurasi, hasil terakhir.
- Panduan dependensi dan daftar shortcut.

---

## Panduan Install

Pilih cara termudah sesuai sistem operasimu — tidak perlu build dari source.

### Windows (Windows 10 / 11 · 64-bit)

1. Unduh file `cetakin-v0.1.1-windows-x64.exe` dari [GitHub Releases](https://github.com/Digafirlana/cetakin/releases) atau melalui [cetakindong.vercel.app](https://cetakindong.vercel.app/#install).
2. Jalankan file `.exe` yang sudah diunduh. Jika muncul peringatan **Windows SmartScreen**, klik **More info** lalu pilih **Run anyway**.
3. Langsung pakai — aplikasi bersifat *portable* tanpa proses instalasi tambahan dan bisa dipindahkan ke folder mana saja. Tidak butuh akun, Rust, atau dependensi lain.

### Linux (x86_64 · GTK 3)

1. Unduh arsip `cetakin-v0.1.1-linux-x64.tar.gz` dari [GitHub Releases](https://github.com/Digafirlana/cetakin/releases) atau melalui [cetakindong.vercel.app](https://cetakindong.vercel.app/#install).
2. Ekstrak arsip dan jalankan script instalasi di terminal:
   ```bash
   tar -xzf cetakin-v0.1.1-linux-x64.tar.gz
   cd cetakin
   ./install.sh
   ```
3. Setelah terpasang, buka **cetakin** dari menu aplikasi. Untuk mode *portable* tanpa install, jalankan `./cetakin` langsung dari folder hasil ekstrak.
4. Pastikan GTK 3 tersedia di sistem (umumnya sudah terpasang; di Debian/Ubuntu jalankan `sudo apt install libgtk-3-0`). Untuk cetak langsung diperlukan CUPS (`lp`), dan LibreOffice bersifat opsional untuk konversi Word.

### Verifikasi Unduhan (SHA-256)

Sebelum menjalankan file rilis, kamu bisa mencocokkan checksum SHA-256 berikut:

- **Windows** (`cetakin-v0.1.1-windows-x64.exe`):
  ```text
  b04c9ccef233724123731c51ee44e063ff33b2a27ed3810a6d6727f17c050956
  ```
- **Linux** (`cetakin-v0.1.1-linux-x64.tar.gz`):
  ```text
  3157260b5fb3366748d09ecf4dc2218a4660ea9c25fb4eae858067b8a6e3b674
  ```

Cek cepat lewat terminal:
- Linux: `sha256sum cetakin-v0.1.1-linux-x64.tar.gz`
- Windows (PowerShell): `Get-FileHash .\cetakin-v0.1.1-windows-x64.exe -Algorithm SHA256`

---

## Persyaratan (Build dari Source)

### Linux (Debian/Ubuntu)
```bash
sudo apt update
sudo apt install build-essential pkg-config libgtk-3-dev \
  poppler-utils libreoffice imagemagick cups-client
```

- `libgtk-3-dev` dibutuhkan oleh dialog file (`rfd`).
- `poppler-utils` menyediakan `pdftoppm` dan `pdftotext`.
- `libreoffice` untuk konversi Word → PDF dengan layout asli.
- `imagemagick`, `cups-client` bersifat opsional.

### Windows
- **Rust toolchain** (MSVC): https://rustup.rs
- **Build Tools for Visual Studio** (C++ workload).
- Opsional: LibreOffice, Poppler for Windows, ImageMagick — tambahkan foldernya ke `PATH`.

---

## Build & Jalankan

```bash
# Jalankan langsung (development)
cargo run

# Build release
cargo build --release

# Uji unit
cargo test
```

Binary hasil build:

- Linux: `target/release/cetakin`
- Windows: `target\release\cetakin.exe`

### Paket rilis

Setelah kedua build selesai, susun artefak `.exe` dan `.tar.gz` beserta checksum:

```bash
cargo build --release
cargo build --release --target x86_64-pc-windows-gnu
./packaging/package.sh
```

Hasilnya ada di `dist/`:

- `cetakin-v0.1.1-windows-x64.exe` (+ `.sha256`)
- `cetakin-v0.1.1-linux-x64.tar.gz` (+ `.sha256`)

Arsip Linux berisi binary, `install.sh`, `cetakin.desktop`, dan ikon hicolor.

Untuk build yang lebih cepat di laptop/PC ringan:

```bash
CARGO_BUILD_JOBS=1 cargo build --release
```

### Ukuran binary

Profil `dev` tidak menyertakan debug info, sehingga `cargo run` menghasilkan
binary sekitar **25 MB** (sebelumnya ~380 MB). Profil `release` juga sudah
memakai `strip`, jadi binary distribusi jauh lebih kecil lagi.

Jika butuh backtrace dengan nomor baris saat debugging, jalankan sekali dengan
debug info tanpa mengubah pengaturan permanen:

```bash
CARGO_PROFILE_DEV_DEBUG=2 CARGO_PROFILE_DEV_STRIP=none cargo run
```

---

## Shortcut

| Tombol | Aksi |
| --- | --- |
| `Ctrl + O` | Impor foto |
| `Ctrl + S` | Simpan PDF (lembar foto / polaroid) |
| `Ctrl + P` | Cetak (lembar foto / polaroid) |
| `Esc` | Batalkan dialog konfirmasi |

Drag & drop file ke jendela:
- Tab **Cetak Foto** → gambar masuk ke daftar foto, dokumen dialihkan ke Konversi.
- Tab **Cetak Polaroid** → gambar masuk ke daftar foto polaroid.
- Tab **Pemindai** → gambar pertama dimuat sebagai sumber scan.
- Tab **Konversi** → semua file didukung ditambahkan.
- Tab **Alat** → gambar pertama dipilih sebagai objek inspeksi.

---

## Catatan Teknis

- PDF dibuat dengan `printpdf`; PDF → Word memakai `lopdf` + penulis OOXML minimal (`zip`).
- Konversi berat dijalankan di thread latar agar UI tetap responsif.
- Preferensi disimpan sebagai JSON di:
  - Linux: `~/.config/cetakin/prefs.json`
  - Windows: `%APPDATA%\cetakin\prefs.json`
- Tanpa komponen eksternal, aplikasi tetap dapat menyusun foto, membuat PDF, dan mengompres gambar. Konversi Word akan memakai renderer teks internal.

---

## Struktur Proyek

```
src/
  main.rs         Bootstrap jendela, ikon, eframe
  app.rs          State aplikasi, Tab, handler shortcut & drag-drop
  photos.rs       Daftar foto, rotasi, thumbnail, pemetaan ke layout
  jobs.rs         Job latar belakang & toast notifikasi
  prefs.rs        Muat, simpan, dan reset preferensi
  ui_chrome.rs    Sidebar, header, banner hero, dan Dynamic Island
  ui_common.rs    Widget UI bersama (kartu, slider, dashed rect)
  util.rs         Helper path & filesystem
  model.rs        Tipe pengaturan, preset kertas/foto/margin
  layout.rs       Mesin tata letak halaman & garis potong
  image_utils.rs  EXIF, thumbnail, DPI, crop/contain
  pdf_export.rs   Ekspor lembar foto & PDF teks
  polaroid.rs     Bingkai, tata letak, dan ekspor PDF polaroid
  convert.rs      Konversi gambar/PDF/Word, printer, deteksi tool
  docx.rs         Penulis & pembaca DOCX
  scan.rs         Deteksi tepi, koreksi perspektif, pemutihan dokumen
  theme.rs        Palet terang/gelap selaras website cetakin, kartu, tombol, ikon garis
  ui_sheet.rs     Tab Cetak Foto
  ui_polaroid.rs  Tab Cetak Polaroid
  ui_history.rs   Tab Riwayat
  ui_scan.rs      Tab Pemindai Dokumen
  ui_convert.rs   Tab Konversi
  ui_tools.rs     Tab Alat & Pengaturan
packaging/
  install.sh      Pemasang Linux (binary, ikon, .desktop)
  cetakin.desktop Entri menu aplikasi Linux
  package.sh      Pembuat artefak rilis di dist/
```

---

## Aset Brand

Semua aset diturunkan dari `assets/icon1.png` (1080 × 1080) dan disimpan di `assets/`:

| Berkas | Kegunaan |
| --- | --- |
| `assets/icon1.png` | Sumber utama logo (1080 × 1080) |
| `assets/icon-256.png` | Ikon jendela & avatar sidebar (ditanam di binary) |
| `assets/icon-512.png` | Ikon resolusi tinggi untuk toko aplikasi/installer |
| `assets/cetakin.ico` | Ikon Windows multi-ukuran (16–256 px) |
| `assets/icons/cetakin-*.png` | PNG per ukuran untuk paket Linux (`.desktop`) |
| `assets/logo.png` | Logo bersih dengan latar transparan |

`build.rs` menanam `assets/cetakin.ico` ke `cetakin.exe` lewat `winresource`
(hanya saat target Windows), sehingga ikon di desktop, Start Menu, taskbar, dan
shortcut otomatis memakai logo Cetakin. Build di Linux tidak terpengaruh.

---

## Lisensi

MIT
