# Scriptora

- `Scriptora_1.0.3_x64-setup.exe`: installer (belum dirakit; jalankan `rakit-installer.bat` setelah dites).
- Jalankan dari kode (terminal VS Code di folder ini): `cargo run --release -p pembaca-bab`.
  Saat dijalankan begini, data tetap di `Dokumen\PembacaBab`.
- `rakit-installer.bat`: membuat installer sendiri (hasilnya di `target\release\bundle\nsis`).

Proyek disimpan di `data\` di dalam folder instalasi (biasanya `%LOCALAPPDATA%\Scriptora`). Data lama di
`Dokumen\PembacaBab\` disalin sekali; aslinya tetap ada. Menghapus aplikasi tidak menghapus folder `data`.

## Yang dibutuhkan di komputer
Suara Edge, video, dan thumbnail memakai Python yang sudah terpasang:

    py -3 -m pip install edge-tts pillow imageio-ffmpeg pywhispercpp

Video bersuara Gemini juga butuh `pywhispercpp` dan model Whisper. Model yang sudah ada di komputer
dipakai (model bisa dipilih di tab Video); kalau tidak ada, diunduh ke `model\` di folder instalasi. Membaca, memutar, suara Gemini, deskripsi, dan impor EPUB tidak butuh Python.

## Tab
- **Baca**: baca dan putar; tombol ✕ membuang paragraf dari suara dan video (berkas asli tidak diubah).
- **Buat suara**: Edge atau Gemini, banyak key, prioritas model, kamus.
- **Video**: pratinjau halaman, lalu buat video dari bab yang dicentang.
- **Daftar video**: judul, deskripsi, thumbnail.
- **Pengaturan**: warna, huruf, gambar latar, maskot, teks deskripsi per proyek.

## Impor EPUB
EPUB dianggap sudah berbahasa Indonesia; aplikasi tidak menerjemahkan.
