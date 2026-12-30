# Scriptora

- Jalankan dari kode (terminal VS Code di folder ini): `cargo run --release -p pembaca-bab`.
  Saat dijalankan begini, data diambil dari folder instalasi yang tertulis di `folder_instalasi.txt`
  (atau variabel `SCRIPTORA_PASANG`). Kalau tidak ada, data di `Dokumen\PembacaBab`.
- `rakit-installer.bat`: membuat installer sendiri (hasilnya di `target\release\bundle\nsis`).

Proyek disimpan di `data\` di dalam folder instalasi (biasanya `%LOCALAPPDATA%\Scriptora`). Pemasangan
baru mulai kosong; tidak ada data yang disalin otomatis. Untuk membawa data sendiri, tutup aplikasi lalu salin
isi folder lama ke `data\`. Menghapus aplikasi tidak menghapus folder `data`.

## Yang dibutuhkan di komputer
Suara Edge, video, dan thumbnail memakai Python yang sudah terpasang:

    py -3 -m pip install edge-tts pillow imageio-ffmpeg pywhispercpp

Video bersuara Gemini juga butuh `pywhispercpp` dan model Whisper. Model yang sudah ada di komputer
dipakai; kalau tidak ada, diunduh ke `model\` di folder instalasi. Membaca, memutar, suara Gemini, deskripsi, dan impor EPUB tidak butuh Python.

## Tab
- **Baca**: baca dan putar; tombol ✕ membuang paragraf dari suara dan video (berkas asli tidak diubah). MP3 bab itu diganti nama menjadi `.mp3.lama`; buat lagi MP3-nya.
- **Buat suara**: Edge atau Gemini, banyak key, prioritas model, kamus.
- **Video**: pratinjau halaman, lalu buat video dari bab yang dicentang.
- **Daftar video**: judul, deskripsi, thumbnail.
- **Pengaturan**: warna, huruf, gambar latar, maskot, teks deskripsi per proyek.

## Ekstensi AI Studio
Pasang: buka `chrome://extensions`, nyalakan Developer mode, **Load unpacked**, pilih folder `ekstensi`.
Sesudah berkasnya berubah, tekan tombol muat ulang di halaman itu. Muat ulang juga tab AI Studio yang sedang terbuka.
Kalau tab Audio (generate-speech) sudah terbuka, tombol **AI Studio** mengisi tab itu; tab baru yang sempat muncul langsung ditutup.
Suara yang diunduh dari bagian yang diisi ekstensi disimpan sebagai `Downloads\Scriptora\Ch 12\Ch 12 Bagian 2.wav`.
Tombol **Upload ke YouTube/TikTok** membuat ekstensi memasang video, judul, dan deskripsi di halaman upload; tombol lanjut/posting tetap ditekan sendiri.
Sekali saja: di `chrome://extensions` > **Details** ekstensi Scriptora, nyalakan **Allow access to file URLs**.

## Render animasi cerita
**Salin prompt animasi** di detail bab, tempel di Claude bersama suara narasinya. Claude mengirim zip berisi kode;
render di kolom kanan halaman bab, tinjau videonya, lalu **Simpan**. Video masuk tab Video dan zip dihapus setelah tersimpan.
Video bab itu tampil di halaman yang sama dan bisa diganti (video atau zip) selama belum ditandai diunggah.
Butuh Python (`imageio-ffmpeg`) dan Edge atau Chrome. `coba_render.bat` membuka alat coba terpisah (zip tidak dihapus).

## Impor EPUB
EPUB dianggap sudah berbahasa Indonesia; aplikasi tidak menerjemahkan.
