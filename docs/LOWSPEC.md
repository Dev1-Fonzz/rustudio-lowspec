# Profil low-spec (Android Infinix Smart 10 Plus dan Windows 10 Dell 3180)

Profil ini memberi **nilai lalai** yang lebih ringan pada peranti RAM kecil atau CPU
sedikit teras. Ia tidak membuang apa-apa fungsi. Tetapan yang pengguna simpan, atau
pembolehubah persekitaran, sentiasa mengatasi profil ini. Kod: `crates/rustudio-core/src/lowspec.rs`.

## Apa yang berubah

| Perkara | Biasa | Low-spec | Sebab |
|---|---|---|---|
| Had FPS editor (`fps`) | Unlimited | 30 FPS | Skrin 120 Hz + GPU kecil: tanpa had aplikasi cuba 120 fps, panas lalu throttle. |
| Thread physics (`par_pool`) | min(4, semua thread) | satu thread kurang daripada semua thread (sekurang-kurangnya 1) | Pada CPU 2 teras, pool physics bersaing dengan thread utama dan render. Pool 1 thread tidak digunakan, jadi physics berjalan bersiri. |
| Resolusi 3D editor | Ikut tetapan "3D resolution" (lalai Android 50%) sepanjang masa | Ikut tetapan semasa kamera bergerak atau seret; 100% apabila pandangan diam 0.35 saat | HD bila memerhati, ringan bila bergerak. Hanya saiz render 3D berubah. Lihat `settle_res.rs`. Matikan: `RUSTUDIO_SETTLE_RES=0`. |
| Bajet tekstur (desktop RAM kecil) | Ikut GPU (integrated: sehingga ratusan MiB) | RAM <= 3.5 GiB: part 128 MiB, GUI/FX 64 MiB; <= 5 GiB: 192 / 128 MiB | GPU integrated berkongsi RAM; place besar memenuhi RAM lalu sistem paging ke pemacu perlahan. Atasi: `RUSTUDIO_TEXTURE_VRAM_MB`, `RUSTUDIO_GUI_VRAM_MB`. |
| Highlight Join Surfaces semasa seret | Dikira setiap frame untuk semua part yang dibawa | Dilangkau jika lebih 24 part dibawa | Alih satu model besar tanpa pengiraan muka per frame. Hanya warna pratonton; sambungan tetap dibuat apabila seret tamat. |
| Auto-Recovery | Setiap 5 minit (jika berubah) | Setiap 1 minit (jika berubah) | App mungkin ranap semasa seret; fail pemulihan yang baru menjimatkan susun semula. Snapshot ialah salinan copy-on-write O(1), enkod berjalan di thread lain. Tetapan pengguna mengatasi. |

Yang **tidak** diubah (sudah ada dalam RuStudio): mod weak-GPU (`RUSTUDIO_LOWEND`), kualiti
Automatic bermula dari tahap 1, bajet tekstur Android mengikut RAM, pemangkasan cache
semasa app digantung.

Nilai 30 FPS dan ambang di bawah ialah **anggaran** untuk perkakasan kelas 2 teras / 4 GB,
bukan hasil ukuran pada peranti sebenar. Ukur dengan `--bench` (lihat `docs/PROFILING.md`)
sebelum menukar.

## Bila profil aktif (padanan pertama menang)

1. `RUSTUDIO_LOWSPEC=1` atau `=0` ketika run: paksa hidup / mati.
2. Binaan dengan `RUSTUDIO_LOWSPEC_BUILD=1` semasa compile (workflow low-spec): hidup.
3. Windows dan Android sahaja: jumlah RAM <= 5 GiB, atau CPU <= 2 thread.
   Linux, macOS, iOS dan web tidak berubah. Pengesanan perkakasan dimatikan dalam run CI
   (`CI`, `GITHUB_ACTIONS`) dan run deterministik (`RUSTUDIO_DETERMINISTIC`), supaya runner
   2-vCPU tidak mengubah apa yang diukur oleh ujian.

Log: cari `rustudio::lowspec` dalam fail log apabila profil hidup.

## Ubah nilai

- FPS: `File > Studio Settings > rustudio > Performance > Editor frame limit`
  (pilih 60 atau "Unlimited" untuk mengatasi 30). Atau `RUSTUDIO_PERF_FPS=60`.
- Thread physics: `RUSTUDIO_PHYSICS_THREADS=2` (nilai eksplisit mengatasi profil).
- Matikan profil: `RUSTUDIO_LOWSPEC=0`.

## Bina melalui GitHub Actions

Dua workflow manual (tab Actions > pilih workflow > Run workflow). Tidak berjalan pada push,
jadi `ci.yml` sedia ada tidak terjejas.

- `lowspec-android.yml`: APK `arm64-v8a` (Smart 10 Plus ialah ARM 64-bit, Android 15).
  Pilih `armeabi-v7a` hanya jika telefon menjalankan sistem 32-bit.
  Tanpa secret tandatangan, kunci debug baharu dibuat setiap run, jadi nyahpasang app lama
  sebelum memasang APK baharu. Untuk kunci tetap, tambah secret repo
  `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASS`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASS`.
- `lowspec-windows.yml`: ZIP `rustudio-windows-x64-lowspec.zip` dengan `rustudio.exe`,
  pelancar `RuStudio-LowSpec.cmd` dan skrip USB (lihat `tools/windows/BACA-SAYA.txt`).

## Windows dan pemacu USB luaran

Ekstrak ZIP terus ke USB dan buka `RuStudio-LowSpec.cmd`. Ia menetapkan `RUSTUDIO_LOWSPEC=1`
dan `RUSTUDIO_CACHE_DIR=<folder>\data\cache`, jadi cache aset berada pada USB.
`Link-Data-To-This-Drive.cmd` mencipta junction `%LOCALAPPDATA%\rustudio` ke USB (tanpa admin;
tidak menyentuh folder sedia ada yang berisi data). Sambung USB sebelum membuka RuStudio.
Jika app ranap ketika dibuka, cuba `RuStudio-LowSpec-DX12.cmd` (`WGPU_BACKEND=dx12`).

## Had yang perlu diketahui

- Tiada peranti sebenar tersedia semasa perubahan ini dibuat: ujian unit dan `cargo check`
  sahaja. Prestasi sebenar pada Smart 10 Plus dan Dell 3180 belum diukur.
- Ranap yang berpunca daripada pemacu grafik, atau kehabisan RAM 4 GB pada tempat/place yang
  sangat besar, tidak diselesaikan oleh profil ini. Bina place yang lebih kecil atau pecahkan
  kepada beberapa place.

## Untuk penyumbang

Projek ini bertujuan berjalan pada telefon dan komputer murah, bukan satu model tertentu.
Profil menyesuaikan diri dengan RAM dan bilangan CPU yang dikesan, bukan nama peranti.
Ambang ada di `crates/rustudio-core/src/lowspec.rs` (`LOW_RAM_BYTES`, `LOW_CPU_THREADS`,
`FPS_DEFAULT`) dan diuji dengan ujian unit. Perubahan baharu mestilah hanya mengubah nilai
lalai di bawah `lowspec::active()`, supaya tetapan pengguna dan peranti kuat tidak terjejas.
Laporkan prestasi bersama model peranti, RAM, dan log (`rustudio::lowspec`) supaya ambang boleh
ditala dengan ukuran sebenar. Lesen projek: GPL-3.0-only (lihat `LICENSE`); karya terbitan mesti kekal GPL-3.0 dan mengekalkan `CREDITS.md`.

## Jika app ranap (Android)

Selepas membuka semula, buka panel Output: laporan ranap yang belum dipaparkan disenaraikan di situ.
Atau menu utama > "Debug Report & Preview..." > "Copy Report" (merangkumi laporan ranap terkini,
dengan backtrace), kemudian tampal untuk dianalisis. Laporan juga disimpan di
`Android/data/<package>/files/Logs/crash/` (Android 13+ sering menyekat fail manager daripada
folder ini, jadi guna Copy Report).

## Panel prestasi & Unlock (telefon)

Menu telefon > tab tetapan: **PERFORMANCE MODE** - Saver (33%, tanpa bayang/glow/SSAO/rumput, 30 FPS), Balanced (50%), Sharp (75%). Guna tetapan sedia ada, boleh ditukar semula satu-satu. Ada juga **Auto-Save Now**, status Auto-Recovery dan **Unlock All**. Butang Lock pada bar bertukar kepada **Unlock** bila objek terpilih dikunci. Objek terkunci tidak boleh dipilih di viewport: tekan lama pada ruang kosong/rumput, kemudian **Unlock All Locked Parts**, atau cari `locked=true` dalam Explorer.

## Seret model berat (kaku sebelum ranap)

Bila seret panah gizmo, editor mengira "soft snap" untuk semua part dalam lorong 2000 stud dan membina geometri setiap satu di thread UI. Dalam mod low-spec had ini kini 300 part dan jarak 256 stud (`SOFT_SNAP_BUDGET` dalam `src/part_drag.rs`). Join Surfaces automatik semasa lepas seret dilangkau bila lebih 200 part dipilih. Tetapan penuh kembali jika `RUSTUDIO_LOWSPEC=0`.

Jika drag berat masih kaku: salin Debug Report dan cari baris `slow drag phase:` - ia nyatakan fasa (drag start / update / finish / prepare joints / soft snap scan) dan masa dalam milisaat.

## Kotak hitam (alat diagnosis terbina dalam)

Fail: `crates/rustudio-core/src/blackbox.rs`. Rekod ditulis ke `Android/data/io.github.rippelz.rustudio/files/Logs/blackbox/blackbox.log` (sesi semasa) dan `blackbox.prev.log` (sesi sebelum). Setiap 2 saat: RAM guna, RAM bebas dan langkah UI yang sedang berjalan (`a > b > c`). Langkah lebih 80 ms direkod sebagai `slow`, pembekuan sebagai `stall`, ralat program sebagai `panic`.

Selepas app ranap dan dibuka semula, panel Output memaparkan diagnosis ringkas (contoh: RAM bebas rendah, atau beku dalam langkah tertentu). Untuk hantar: menu telefon > Display > **Copy Stability Report** (di bawah STATUS), kemudian tampal. Debug Report juga ada bahagian `blackbox`.

Menambah langkah yang dijejak: letak `let _s = rustudio_core::blackbox::span("nama");` (atau `bench::scope`) pada fungsi di thread UI. Jangan letak dalam gelung per-part.

## Export / import model objek dari telefon

Menu telefon > bahagian SAVE: **Save Model File** simpan objek terpilih sebagai `.rbxm` (bukan seluruh map). **Import Model/Image** membuka pemilih fail telefon (galeri atau fail) untuk `.rbxm`, model 3D, gambar atau audio. Gambar yang dimasukkan sebagai Decal/Texture dipaparkan secara setempat; untuk dilihat pemain lain di Roblox ia tetap perlu dimuat naik melalui akaun Roblox.

## Lag bila insert model ke dalam place besar

Sebelum ini setiap insert membaca semua instance Workspace untuk mencari ketinggian pendaratan. Dalam mod low-spec (5000+ part) kini ia hanya menanyakan part di bawah tapak model melalui indeks ruang. Langkah direkod sebagai `insert boxes` dan `paste imported model` dalam kotak hitam; jika masih lambat, cari dua nama itu dalam Stability Report.

## Semua fitur desktop di telefon

**Tools dock** sentiasa kelihatan di bawah bar atas: satu jalur ikon yang boleh disorong kiri-kanan, dikumpul ikut kategori (BUILD, VIEW, TEST, PANELS, SCRIPT/UI, EXPORT, PROJECT). Tekan anak panah di kiri jalur untuk lipat jadi satu butang "Tools"; menu telefon > ALL FEATURES > Tools Dock juga menghidup/matikannya: Terrain, Weld, Constraint, MicroProfiler, Version History, Export OBJ/glTF, Collision Groups dan lain-lain. Ikon yang kelabu bermaksud tidak tersedia pada masa itu (contoh perlu pilih objek). Butang **Search** di sebelahnya membuka palet arahan. Menambah alat: edit jadual `TOOLS` dalam `src/mobile_tools.rs`.

## Sejarah sesi (kotak hitam)

Rekod 12 sesi terakhir disimpan dalam `Android/data/io.github.rippelz.rustudio/files/Logs/blackbox/history/`, kekal walaupun app ditutup dan dibuka berulang kali. Debug Report (Settings) memuatkan ringkasan 5 sesi lama: baris mula, dua tetingkap masa-setiap-langkah terakhir, ralat/beku, dan sama ada sesi tamat dengan normal. Setiap sesi dihadkan saiznya dan fail lama dipadam automatik.

## Build lowspec untuk semua platform (GitHub Actions)

Semua dicetus manual: Actions > pilih nama > Run workflow. Setiap satu sama dengan job asal dalam `ci.yml`, tetapi profil lowspec dimasukkan semasa binaan (`RUSTUDIO_LOWSPEC_BUILD=1`) dan hasilnya bernama `-lowspec`.

| Workflow | Hasil |
| --- | --- |
| Android APK (low-spec) | APK arm64 atau arm32 |
| Windows x64 (low-spec) | ZIP dengan pelancar USB |
| iOS IPA (low-spec) | `.ipa` tidak bertandatangan |
| macOS app (low-spec) | `rustudio.app` universal dalam ZIP |
| Linux x64 and ARM64 (low-spec) | dua `.tar.gz` |
| Web (low-spec) | `rustudio-web-lowspec.tar.gz` |

Nota: pada iOS, macOS, Linux dan Web, profil lowspec hanya hidup kerana ia dimasukkan semasa binaan. Pengesanan RAM/CPU automatik hanya untuk Windows dan Android. Hanya Android dan Windows pernah diuji pada peranti sebenar; yang lain baru melepasi binaan di GitHub bila kau jalankan.
