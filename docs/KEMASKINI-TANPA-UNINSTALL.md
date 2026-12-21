# Kemas kini RuStudio tanpa uninstall (Android)

Android hanya benarkan pasang atas versi lama jika **tiga** perkara sama/lebih tinggi:

1. Nama pakej sama: `io.github.rippelz.rustudio` (sudah sama).
2. `versionCode` lebih tinggi: workflow `lowspec-android.yml` kini set `1103000 + nombor run` secara automatik.
3. **Kunci tandatangan sama.** Tanpa rahsia di bawah, setiap run GitHub Actions buat kunci sementara baharu, jadi Android tolak ("App not installed") dan kau mesti uninstall dahulu.

## Sediakan satu kunci tetap (sekali sahaja)

Dengan Java (`keytool`) di komputer atau Termux (`pkg install openjdk-17`):

```
keytool -genkeypair -v -keystore rustudio-release.keystore -alias rustudio -keyalg RSA -keysize 2048 -validity 10000
base64 -w0 rustudio-release.keystore > keystore.b64
```

Di GitHub: Settings > Secrets and variables > Actions > New repository secret. Cipta empat rahsia:

| Nama | Nilai |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | kandungan `keystore.b64` |
| `ANDROID_KEYSTORE_PASS` | kata laluan keystore |
| `ANDROID_KEY_ALIAS` | `rustudio` |
| `ANDROID_KEY_PASS` | kata laluan kunci |

Peraturan penting:
- **Jangan** letak fail keystore atau kata laluan dalam repo, chat atau ZIP. Simpan salinan di tempat selamat: jika hilang, kau tak boleh lagi kemas kini tanpa uninstall.
- Pasang APK pertama dengan kunci ini selepas **uninstall sekali** (kunci lama berbeza). Selepas itu semua versi baharu boleh dipasang terus atas yang lama, data app kekal.
- Jika kunci terdedah, tukar kunci (CRRP) dan uninstall sekali lagi.
