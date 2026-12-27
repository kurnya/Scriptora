"""Video tegak 1080x1920: tiap layar berisi 1-2 paragraf, berganti saat suaranya selesai. Semua dirakit lokal."""
import base64
import bisect
import collections
import difflib
import functools
import hashlib
import io
import json
import os
import urllib.error
import urllib.request
import re
import shutil
import subprocess
import tempfile
import threading
import time
import wave
from pathlib import Path

LEBAR, TINGGI, TEPI = 1080, 1920, 80
ATAS, BAWAH = 220, 1740  # batas area teks
FPS, RATE = 25, 24000  # 25 = laju bawaan gambar di ffmpeg, cukup halus untuk transisi
DETIK_PEMBUKA = 4
BINGKAI_TRANSISI = 15  # 0,6 detik
JEDA = 0.4  # detik hening di akhir tiap layar
BINGKAI = RATE // FPS * 2  # byte PCM per bingkai gambar; panjang suara dibulatkan ke sini agar tidak bergeser
LATAR, TINTA, REDUP = "#f6f3ec", "#2b302d", "#7a7f78"
UKURAN, TINGGI_BARIS, SELA = 48, 78, 44
# tanpa jendela, dan ffmpeg mengalah pada program lain
TANPA_JENDELA = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)
FOLDER_MODEL = [Path(__file__).resolve().parent / "model", Path(r"D:\App\wemeet.bot\data\models")]
BAWAAN = {"latar": LATAR, "tinta": TINTA, "redup": REDUP, "fon": "", "nama_tanda": "", "latar_gambar": ""}
FON = ""  # berkas fon pilihan; kosong = Georgia
MASKOT = Path(__file__).resolve().parent / "watermark.png"
LATAR_GAMBAR = None
JUDUL_SAMPUL = "LORD OF THE MYSTERIES"


def atur(tampilan, proyek, judul_sampul):
    """Tampilan per proyek: warna, fon, gambar latar, maskot, nama di bawah halaman."""
    global LATAR, TINTA, REDUP, FON, MASKOT, LATAR_GAMBAR, NAMA_TANDA, JUDUL_SAMPUL
    t = {**BAWAAN, **{k: v for k, v in tampilan.items() if v}}
    LATAR, TINTA, REDUP, FON = t["latar"], t["tinta"], t["redup"], t["fon"]
    NAMA_TANDA = tampilan.get("nama_tanda", "")
    MASKOT = Path(tampilan.get("maskot") or Path(proyek) / "maskot.png")
    gambar = Path(proyek) / t["latar_gambar"] if t["latar_gambar"] else None
    LATAR_GAMBAR = gambar if gambar and gambar.is_file() else None
    JUDUL_SAMPUL = judul_sampul
    for f in (_tanda, _dasar_gambar, _layar_pratinjau):
        f.cache_clear()


@functools.lru_cache(maxsize=2)
def _dasar_gambar(lebar, tinggi):
    from PIL import Image, ImageOps
    with Image.open(LATAR_GAMBAR) as asli:
        g = ImageOps.fit(asli.convert("RGB"), (lebar, tinggi), Image.LANCZOS)
    # shortcut: tudung warna latar tetap 55% agar teks terbaca; jadikan pengaturan bila diminta
    return Image.blend(g, Image.new("RGB", g.size, LATAR), 0.55)


def _dasar(lebar=LEBAR, tinggi=TINGGI):
    from PIL import Image
    return _dasar_gambar(lebar, tinggi).copy() if LATAR_GAMBAR else Image.new("RGB", (lebar, tinggi), LATAR)


def _campur(a, b, porsi):
    from PIL import ImageColor
    return tuple(round(x + (y - x) * porsi) for x, y in zip(ImageColor.getrgb(a), ImageColor.getrgb(b)))


def _fon(ukuran):
    from PIL import ImageFont
    win = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Fonts"
    for f in (*([Path(FON)] if FON else []), win / "georgia.ttf", win / "times.ttf", Path("/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf")):
        if f.exists():
            return ImageFont.truetype(str(f), ukuran)
    raise RuntimeError("Tidak menemukan fon untuk video (Georgia atau Times New Roman).")


def bungkus(teks, fon, lebar=LEBAR - 2 * TEPI):
    """Potong jadi baris-baris dengan sisa ruang semerata mungkin, supaya rata kiri-kanan tidak renggang."""
    kata = []
    for k in teks.split():
        while fon.getlength(k) > lebar:  # "kata" tanpa spasi yang lebih lebar dari layar
            i = next(i for i in range(len(k), 0, -1) if fon.getlength(k[:i]) <= lebar)
            kata.append(k[:i])
            k = k[i:]
        kata.append(k)
    n = len(kata)
    terbaik = [(0.0, n)] * (n + 1)  # (biaya mulai dari kata ke-i, awal baris berikutnya)
    for i in range(n - 1, -1, -1):
        pilihan = []
        for j in range(i + 1, n + 1):
            panjang = fon.getlength(" ".join(kata[i:j]))
            if panjang > lebar and j > i + 1:
                break
            renggang = 0 if j == n else max(0, 1 - panjang / lebar) ** 3  # baris terakhir boleh pendek
            pilihan.append((0.05 + renggang + terbaik[j][0], j))
        terbaik[i] = min(pilihan)
    baris, i = [], 0
    while i < n:
        j = terbaik[i][1]
        baris.append(" ".join(kata[i:j]))
        i = j
    return baris


def _pecah(paragraf, fon, maks):
    """Paragraf yang tidak muat satu layar dipotong di akhir kalimat (terpaksa: di akhir baris)."""
    if len(bungkus(paragraf, fon)) <= maks:
        return [paragraf]
    potongan, kini = [], ""
    for kalimat in re.split(r'(?<=[.!?\u2026])\s+|(?<=[.!?\u2026]["\u201d\u2019])\s+', paragraf):
        coba = f"{kini} {kalimat}".strip()
        if len(bungkus(coba, fon)) <= maks:
            kini = coba
            continue
        if kini:
            potongan.append(kini)
        baris = bungkus(kalimat, fon)
        while len(baris) > maks:
            potongan.append(" ".join(baris[:maks]))
            baris = baris[maks:]
        kini = " ".join(baris)
    return potongan + [kini] if kini else potongan


def susun_layar(judul, paragraf, fon, fon_judul):
    """Daftar layar satu bab: {"judul": baris judul (layar pertama), "teks": paragraf di layar itu}."""
    baris_judul = bungkus(judul, fon_judul)
    ruang = BAWAH - ATAS
    sisa_judul = ruang - len(baris_judul) * TINGGI_BARIS - 2 * SELA
    maks = max(1, sisa_judul // TINGGI_BARIS)  # berlaku juga untuk layar lain: potongan pasti muat di mana pun
    layar, kini, tinggi = [], {"judul": baris_judul, "teks": []}, ruang - sisa_judul
    for p in (q for asli in paragraf for q in _pecah(asli, fon, maks)):
        t = len(bungkus(p, fon)) * TINGGI_BARIS
        if kini["teks"] and (len(kini["teks"]) == 2 or tinggi + SELA + t > ruang):
            layar.append(kini)
            kini, tinggi = {"judul": [], "teks": []}, 0
        tinggi += (SELA if kini["teks"] else 0) + t
        kini["teks"].append(p)
    return layar + [kini]


def posisi_kata(baris, fon, rata):
    """[(x, kata)] satu baris; bila rata, sisa lebar dibagi ke sela antarkata (rata kiri-kanan)."""
    kata = baris.split()
    if not rata or len(kata) < 2:
        return [(TEPI, baris)]
    sela = (LEBAR - 2 * TEPI - sum(fon.getlength(k) for k in kata)) / (len(kata) - 1)
    x, hasil = TEPI, []
    for k in kata:
        hasil.append((x, k))
        x += fon.getlength(k) + sela
    return hasil


NAMA_TANDA = ""


@functools.lru_cache(maxsize=2)
def _tanda(tinggi=150, persen=85):
    """Gambar watermark (watermark.png di folder aplikasi); None bila filenya dihapus."""
    from PIL import Image
    berkas = MASKOT
    if not berkas.is_file():
        return None
    g = Image.open(berkas).convert("RGBA")
    g = g.resize((round(g.width * tinggi / g.height), tinggi), Image.LANCZOS)
    g.putalpha(g.getchannel("A").point(lambda v: v * persen // 100))
    return g


def gambar_layar(layar, kepala, fon, fon_judul, fon_kecil, tujuan):
    from PIL import Image, ImageDraw
    im = _dasar()
    latar = _tanda(900, 14)
    if latar:  # samar di tengah layar, digambar sebelum teks agar teks tetap di atasnya
        im.paste(latar, ((LEBAR - latar.width) // 2, (TINGGI - latar.height) // 2), latar)
    d = ImageDraw.Draw(im)
    baris_kepala = bungkus(kepala, fon_kecil)[:2]
    for n, s in enumerate(baris_kepala):
        d.text((LEBAR / 2, 130 + (n - (len(baris_kepala) - 1) / 2) * 44), s, font=fon_kecil, fill=REDUP, anchor="mm")
    blok = [bungkus(p, fon) for p in layar["teks"]]
    tinggi = sum(len(b) for b in blok) * TINGGI_BARIS + SELA * max(0, len(blok) - 1)
    if layar["judul"]:
        tinggi += len(layar["judul"]) * TINGGI_BARIS + 2 * SELA
    y = ATAS + max(0, (BAWAH - ATAS - tinggi) // 2)
    for s in layar["judul"]:
        d.text((LEBAR / 2, y), s, font=fon_judul, fill=TINTA, anchor="ma")
        y += TINGGI_BARIS
    y += 2 * SELA if layar["judul"] else 0
    for b in blok:
        for n, s in enumerate(b, start=1):
            for x, kata in posisi_kata(s, fon, n < len(b)):  # baris terakhir paragraf tetap rata kiri
                d.text((x, y), kata, font=fon, fill=TINTA)
            y += TINGGI_BARIS
        y += SELA
    _cap(im, d, fon_kecil)
    _simpan(im, tujuan)


def _cap(im, d, fon_kecil):
    """Watermark kecil di tengah bawah, di luar area teks."""
    tanda = _tanda()
    if tanda:
        x = round((LEBAR - tanda.width - 16 - fon_kecil.getlength(NAMA_TANDA)) / 2)
        im.paste(tanda, (x, BAWAH + 15), tanda)
        d.text((x + tanda.width + 16, BAWAH + 90), NAMA_TANDA, font=fon_kecil, fill=REDUP, anchor="lm")


def _simpan(im, tujuan):
    im.save(tujuan, "PNG", compress_level=1)  # hanya berkas sementara: cepat lebih penting daripada kecil


def gambar_pembuka(pembuka, tujuan):
    """Halaman depan. pembuka: {"novel", "volume" ("Volume 1"), "judul_volume", "bab" ("Chapter 1 - 3")}."""
    from PIL import Image, ImageDraw
    im = _dasar()
    d = ImageDraw.Draw(im)
    baris = []  # (teks, fon, warna, tinggi baris)
    for kunci, ukuran, warna, jarak in (("novel", 88, TINTA, 90), ("volume", 52, REDUP, 0),
                                        ("judul_volume", 72, TINTA, 90), ("bab", 52, REDUP, 0)):
        if pembuka.get(kunci):
            fon = _fon(ukuran)
            isi = bungkus(pembuka[kunci], fon)
            baris += [(s, fon, warna, round(ukuran * 1.35)) for s in isi]
            baris.append(("", fon, warna, jarak or 24))
    y = (TINGGI - sum(b[3] for b in baris)) // 2
    for teks, fon, warna, tinggi in baris:
        if teks:
            d.text((LEBAR / 2, y), teks, font=fon, fill=warna, anchor="ma")
        y += tinggi
    _cap(im, d, _fon(34))
    _simpan(im, tujuan)


def gambar_ilustrasi(sumber, fon_kecil, tujuan):
    """Satu gambar dari bab, dipaskan ke layar tanpa dipotong."""
    from PIL import Image, ImageDraw, ImageOps
    im = _dasar()
    with Image.open(sumber) as asli:
        g = ImageOps.contain(asli.convert("RGBA"), (LEBAR - 80, BAWAH - ATAS), Image.LANCZOS)
    im.paste(g, ((LEBAR - g.width) // 2, (TINGGI - g.height) // 2), g)
    _cap(im, ImageDraw.Draw(im), fon_kecil)
    _simpan(im, tujuan)


def _lembar(a, b, p):
    """Bingkai lembar halaman `a` dibalik dari kanan ke kiri, membuka `b`. p: 0..1."""
    from PIL import Image, ImageOps
    lipat = round(LEBAR * (1 - p))  # garis lipatan
    im = a.copy()
    lebar = LEBAR - lipat
    if lebar <= 0:
        return im
    im.paste(b.crop((lipat, 0, LEBAR, TINGGI)), (lipat, 0))
    _bayang(im, lipat, min(90, lebar), 70, False)  # bayangan lembar di halaman bawahnya
    kiri = max(0, lipat - lebar)
    _bayang(im, max(0, kiri - 60), kiri - max(0, kiri - 60), 55, True)
    # punggung lembar: kertas polos dengan tulisan tembus samar
    punggung = ImageOps.mirror(a.crop((lipat, 0, LEBAR, TINGGI)))
    punggung = Image.blend(punggung, Image.new("RGB", punggung.size, _campur(LATAR, TINTA, 0.04)), 0.88)
    _bayang(punggung, max(0, lebar - 110), min(110, lebar), 45, True)  # lengkung dekat lipatan
    im.paste(punggung.crop((lebar - (lipat - kiri), 0, lebar, TINGGI)), (kiri, 0))
    return im


def _bayang(im, x, lebar, pekat, ke_kanan):
    """Gelapkan jalur [x, x+lebar) secara bergradasi; paling pekat di sisi kanan bila ke_kanan."""
    from PIL import Image
    if lebar < 1:
        return
    topeng = Image.linear_gradient("L").rotate(90 if ke_kanan else -90).resize((lebar, TINGGI))
    im.paste((40, 34, 28), (x, 0, x + lebar, TINGGI), topeng.point(lambda v: v * pekat // 255))


def _susun_bingkai(kerja, halaman, cek_batal):
    """halaman: [(nama png, jumlah bingkai, cara masuk)] -> baris concat, termasuk bingkai transisi.

    Transisi memakai ujung waktu halaman sebelumnya, jadi total durasi dan keselarasan suara tidak berubah.
    """
    from PIL import Image
    daftar = []
    for i, (nama, jumlah, _) in enumerate(halaman):
        berikut = halaman[i + 1] if i + 1 < len(halaman) else None
        n = min(BINGKAI_TRANSISI, jumlah // 2) if berikut else 0
        daftar.append((nama, jumlah - n))
        if not n:
            continue
        cek_batal()
        with Image.open(kerja / nama) as a, Image.open(kerja / berikut[0]) as b:
            a.load(), b.load()
            for k in range(1, n + 1):
                t = k / (n + 1)
                t = t * t * (3 - 2 * t)  # pelan di awal dan akhir
                antara = f"t{i:05d}_{k:02d}.png"
                _simpan(_lembar(a, b, t) if berikut[2] == "lembar" else Image.blend(a, b, t), kerja / antara)
                daftar.append((antara, 1))
    return daftar


def _diam(berkas, detik):
    jumlah = max(1, round(detik * FPS))
    berkas.write(bytes(jumlah * BINGKAI))
    return jumlah


def _buka_halaman(kerja, pcm, pembuka):
    if not pembuka:
        return [], 0
    gambar_pembuka(pembuka, kerja / "pembuka.png")
    n = _diam(pcm, DETIK_PEMBUKA)
    return [("pembuka.png", n, "lembar")], n


def _tutup_halaman(kerja, pcm, gambar, detik, fon_kecil, log):
    halaman, total = [], 0
    for i, sumber in enumerate(gambar if detik > 0 else ()):
        try:
            gambar_ilustrasi(sumber, fon_kecil, kerja / f"g{i:04d}.png")
        except OSError as exc:
            log(f"Gambar dilewati ({Path(sumber).name}): {exc}")
            continue
        n = _diam(pcm, detik)
        halaman.append((f"g{i:04d}.png", n, "pudar"))
        total += n
    return halaman, total


def _kepala(judul, volume):
    v = (volume or {}).get(judul)
    return f"{v} - {judul}" if v else judul


def _fon_video():
    try:
        import PIL  # noqa: F401
    except ImportError:
        raise RuntimeError("Paket pillow belum terpasang. Jalankan: py -3 -m pip install pillow")
    return _fon(UKURAN), _fon(64), _fon(34)


@functools.lru_cache(maxsize=4)
def _layar_pratinjau(judul, paragraf):
    """Tata letak satu bab itu bagian yang lambat; disimpan agar pindah layar tidak menghitung ulang."""
    fon = _fon_video()
    return fon, susun_layar(judul, paragraf, fon[0], fon[1])


def thumbnail(info, tegak=True):
    """Gambar sampul video (JPEG): maskot, volume, dan chapter. info: data halaman depan."""
    from PIL import Image, ImageDraw
    lebar, tinggi = (1080, 1920) if tegak else (1280, 720)
    asli = (LATAR, TINTA) == (BAWAAN["latar"], BAWAAN["tinta"])
    lembut = "#6b5c5a" if asli else REDUP
    g = _dasar(lebar, tinggi)
    cx, cy, r = (540, 870, 390) if tegak else (950, 360, 280)
    topeng = Image.new("L", (8 * r, 8 * r))  # digambar 4x lalu dikecilkan agar tepinya halus
    ImageDraw.Draw(topeng).ellipse((0, 0, 8 * r - 1, 8 * r - 1), fill=255)
    g.paste("#e7dcd8" if asli else _campur(LATAR, TINTA, 0.09), (cx - r, cy - r), topeng.resize((2 * r, 2 * r), Image.LANCZOS))
    d = ImageDraw.Draw(g)

    def tulis(teks, x, y, ukuran, lebar_maks, warna=None, jarak=0.0):
        warna = warna or TINTA
        """Teks di tengah titik (x, y); jarak = sela antarhuruf, sebanding ukuran huruf."""
        if not teks:
            return
        while True:
            fon, sela = _fon(ukuran), ukuran * jarak
            panjang = fon.getlength(teks) + sela * (len(teks) - 1)
            if panjang <= lebar_maks or ukuran <= 20:
                break
            ukuran -= 2
        if not sela:
            d.text((x, y), teks, font=fon, fill=warna, anchor="mm")
            return
        kiri = x - panjang / 2
        for huruf in teks:
            d.text((kiri, y), huruf, font=fon, fill=warna, anchor="lm")
            kiri += fon.getlength(huruf) + sela

    maskot = _tanda(800 if tegak else 610, 100)
    if maskot:
        g.paste(maskot, (cx - maskot.width // 2, cy - maskot.height // 2), maskot)
    # video tegak sering dipotong jadi 4:5 di daftar/beranda: teks tegak dijaga di y 285-1635
    x, muat = (540, 900) if tegak else (340, 520)
    y_novel, y_bab, y_vol, y_bahasa = (385, 1365, 1480, 1580) if tegak else (170, 325, 440, 600)
    tulis(JUDUL_SAMPUL, x, y_novel, 52 if tegak else 34, muat, lembut, 0.18)
    tulis(info["bab"], x, y_bab, 132 if tegak else 84, muat)
    tulis("  \u00b7  ".join(t for t in (info["volume"], info["judul_volume"]) if t), x, y_vol,
          64 if tegak else 44, muat, lembut)
    d.line((x - 40, (y_vol + y_bahasa) // 2, x + 40, (y_vol + y_bahasa) // 2), fill="#c9b8b3" if asli else _campur(LATAR, TINTA, 0.25), width=2)
    tulis("VERSI BAHASA INDONESIA", x, y_bahasa, 40 if tegak else 27, muat, lembut, 0.18)
    tulis(NAMA_TANDA, x, y_bahasa + (60 if tegak else 55), 34 if tegak else 24, muat, lembut)
    buf = io.BytesIO()
    g.save(buf, "JPEG", quality=94)
    return buf.getvalue()


def pratinjau(judul, paragraf, i, volume=""):
    """Satu layar bab persis seperti di video, sebagai PNG base64."""
    (fon, fon_judul, fon_kecil), layar = _layar_pratinjau(judul, tuple(paragraf))
    i = max(0, min(len(layar) - 1, int(i)))
    buf = io.BytesIO()
    gambar_layar(layar[i], _kepala(judul, {judul: volume}), fon, fon_judul, fon_kecil, buf)
    return {"i": i, "total": len(layar), "teks": " ".join(layar[i]["teks"]),
            "src": "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode("ascii")}


def _ffmpeg():
    try:
        import imageio_ffmpeg
        return imageio_ffmpeg.get_ffmpeg_exe()
    except ImportError:
        raise RuntimeError("Paket imageio-ffmpeg belum terpasang. Jalankan: py -3 -m pip install imageio-ffmpeg")


def _rakit(ffmpeg, kerja, part, tujuan, halaman, total_bingkai, cek_batal):
    """Satukan gambar halaman (lihat _susun_bingkai) dan kerja/suara.pcm menjadi MP4."""
    daftar = _susun_bingkai(kerja, halaman, cek_batal)
    baris = [f"file '{nama}'\nduration {n / FPS:.2f}\n" for nama, n in daftar]
    # berkas terakhir diulang: syarat concat ffmpeg agar durasinya dipakai
    (kerja / "daftar.txt").write_text("".join(baris) + f"file '{daftar[-1][0]}'\n", encoding="utf-8")
    with open(kerja / "ffmpeg.log", "wb") as log:
        proses = subprocess.Popen(
            [ffmpeg, "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", "daftar.txt",
             "-f", "s16le", "-ac", "1", "-ar", str(RATE), "-i", "suara.pcm",
             "-vf", f"fps={FPS},format=yuv420p", "-c:v", "libx264", "-preset", "veryfast",
             "-tune", "stillimage", "-c:a", "aac", "-b:a", "96k", "-t", f"{total_bingkai / FPS:.2f}",
             "-movflags", "+faststart", "-f", "mp4", str(part.resolve())],
            cwd=kerja, stderr=log, creationflags=TANPA_JENDELA)
        try:
            while proses.poll() is None:
                cek_batal()
                time.sleep(0.2)
        finally:
            if proses.poll() is None:
                proses.kill()
                proses.wait()
    if proses.returncode:
        raise RuntimeError("ffmpeg gagal: " + (kerja / "ffmpeg.log").read_text(errors="replace")[-400:])
    os.replace(part, tujuan)


# ---------------------------------------------------------------------------
# Video dari MP3 per bab (suara Gemini): waktu pergantian layar dicari dengan Whisper lokal
# ---------------------------------------------------------------------------

# id, berkas, label, ukuran MB, keterangan (daftar yang sama dengan wemeet.bot)
MODEL = [
    ("small-q5", "ggml-small-q5_1.bin", "Small (ringkas)", 190, "paling ringan dan cepat"),
    ("small", "ggml-small.bin", "Small", 488, "cepat, cukup untuk suara yang jelas"),
    ("medium-q5", "ggml-medium-q5_0.bin", "Medium (ringkas)", 539, "seimbang, hemat RAM"),
    ("medium", "ggml-medium.bin", "Medium", 1533, "seimbang"),
    ("turbo-q5", "ggml-large-v3-turbo-q5_0.bin", "Large v3 Turbo (ringkas)", 574, "akurat, ukuran kecil"),
    ("turbo", "ggml-large-v3-turbo.bin", "Large v3 Turbo", 1624, "paling akurat, paling berat"),
]
MODEL_BAWAAN = "turbo-q5"  # diunduh bila komputer belum punya model apa pun
PILIHAN = ""         # "" = otomatis
URL_MODEL = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main"


def semua_model():
    """Berkas model di folder aplikasi, lalu milik aplikasi lain di komputer ini."""
    lain = [Path.home() / ".cache" / "whisper.cpp"]
    for akar in (os.environ.get("APPDATA"), os.environ.get("LOCALAPPDATA")):
        if akar:
            lain += [*Path(akar).glob("*/models"), *Path(akar).glob("*/data/models")]
    return [m for folder in [*FOLDER_MODEL, *lain] for m in folder.glob("ggml-*.bin")]


def daftar_model():
    ada = {}
    for m in semua_model():
        ada.setdefault(m.name, str(m))
    return [{"id": i, "label": label, "mb": mb, "catatan": ket, "jalur": ada.get(berkas, "")}
            for i, berkas, label, mb, ket in MODEL]


def cari_model():
    model = semua_model()
    if PILIHAN:
        berkas = next((m[1] for m in MODEL if m[0] == PILIHAN), "")
        model = [m for m in model if m.name == berkas]
    if model:
        return max(model, key=lambda p: p.stat().st_size)
    raise RuntimeError("Model Whisper tidak ditemukan. Taruh berkas ggml-*.bin di folder 'model' aplikasi.")


def siapkan_model(folder, log, cek_batal, progres):
    """Pakai model yang sudah ada di komputer; kalau tidak ada, unduh ke `folder`."""
    try:
        return cari_model()
    except RuntimeError:
        if not folder:
            raise
    _, berkas, label, mb, _ = next((m for m in MODEL if m[0] == (PILIHAN or MODEL_BAWAAN)))
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    tujuan = folder / berkas
    part = tujuan.with_name(tujuan.name + ".part")
    log(f"Model Whisper {label} belum ada. Mengunduh sekitar {mb} MB (sekali saja)...")
    try:
        with urllib.request.urlopen(f"{URL_MODEL}/{berkas}", timeout=60) as r, open(part, "wb") as f:
            total, ada, persen = int(r.headers.get("Content-Length") or 0), 0, -1
            while potongan := r.read(1 << 20):
                cek_batal()
                f.write(potongan)
                ada += len(potongan)
                if total and ada * 100 // total != persen:
                    persen = ada * 100 // total
                    progres(persen, 100, "Mengunduh model Whisper")
        if not total or ada != total:
            raise OSError("unduhan terpotong")
        os.replace(part, tujuan)
    except OSError as exc:
        raise RuntimeError(f"Gagal mengunduh model Whisper: {exc}. Cek internet lalu coba lagi.")
    finally:
        part.unlink(missing_ok=True)
    log(f"Model disimpan di {tujuan}")
    return tujuan


def kenali(mp3, dibatalkan):
    """[(kata, mulai, selesai)] dalam detik."""
    try:
        import numpy as np
        from pywhispercpp.model import Model
    except ImportError:
        raise RuntimeError("Paket pywhispercpp belum terpasang. Jalankan: py -3 -m pip install pywhispercpp")
    mentah = subprocess.run([_ffmpeg(), "-v", "error", "-i", str(mp3), "-f", "f32le", "-ac", "1", "-ar", "16000", "-"],
                            capture_output=True, check=True, creationflags=TANPA_JENDELA).stdout
    model = Model(str(cari_model()), redirect_whispercpp_logs_to=None, print_progress=False,
                  print_realtime=False,
                  n_threads=max(1, (os.cpu_count() or 4) // 2))  # separuh inti, agar komputer tidak macet
    hasil = model.transcribe(np.frombuffer(mentah, dtype=np.float32), language="id", token_timestamps=True,
                             max_len=1, split_on_word=True, abort_callback=dibatalkan)
    return [(s.text, s.t0 / 100, s.t1 / 100) for s in hasil]


URL_GROQ = "https://api.groq.com/openai/v1/audio/transcriptions"
MODEL_GROQ = ("whisper-large-v3-turbo", "whisper-large-v3")  # urutan pakai; limit Groq dihitung per model


def _kirim_groq(kunci, model, audio, nama="bab.mp3", jenis="audio/mpeg"):
    """Daftar kata dari Groq. Gagal HTTP dilempar sebagai urllib.error.HTTPError."""
    batas = os.urandom(16).hex()
    isian = [("model", model), ("language", "id"), ("response_format", "verbose_json"),
             ("timestamp_granularities[]", "word")]
    badan = "".join(f'--{batas}\r\nContent-Disposition: form-data; name="{n}"\r\n\r\n{v}\r\n' for n, v in isian)
    badan += f'--{batas}\r\nContent-Disposition: form-data; name="file"; filename="{nama}"\r\nContent-Type: {jenis}\r\n\r\n'
    permintaan = urllib.request.Request(
        URL_GROQ, badan.encode() + audio + f"\r\n--{batas}--\r\n".encode(),
        # tanpa User-Agent sendiri, bawaan urllib ditolak Cloudflare di depan Groq
        {"Authorization": f"Bearer {kunci}", "User-Agent": "Scriptora",
         "Content-Type": f"multipart/form-data; boundary={batas}"})
    with urllib.request.urlopen(permintaan, timeout=180) as r:
        return json.load(r).get("words")


def _sebab_groq(exc):
    return {401: "API key ditolak", 403: "akses ditolak", 404: "model tidak tersedia",
            429: "limit habis"}.get(exc.code, f"galat {exc.code}")


def antrean_groq(kunci):
    """[(key, model)]: model pertama di semua key dulu, baru model berikutnya."""
    return [(k, m) for m in MODEL_GROQ for k in kunci]


def kenali_groq(mp3, pilihan, log=print):
    """Sama dengan kenali(), tapi di server Groq. `pilihan`: dari antrean_groq; yang habis dibuang dari daftar."""
    audio = Path(mp3).read_bytes()
    while pilihan:
        kunci, model = pilihan[0]
        try:
            kata = _kirim_groq(kunci, model, audio)
        except urllib.error.HTTPError as exc:
            if exc.code not in (401, 403, 404, 429):
                raise RuntimeError(_sebab_groq(exc))
            log(f"Groq {model}, key \u2026{kunci[-4:]}: {_sebab_groq(exc)}.")
            if exc.code == 429:  # hanya pasangan ini
                pilihan.pop(0)
            elif exc.code == 404:  # modelnya
                pilihan[:] = [p for p in pilihan if p[1] != model]
            else:  # key-nya
                pilihan[:] = [p for p in pilihan if p[0] != kunci]
            continue
        if not kata:
            raise RuntimeError("Groq tidak mengembalikan waktu per kata")
        return [(k["word"], k["start"], k["end"]) for k in kata]
    raise RuntimeError("semua key dan model Groq limit atau ditolak")


def periksa_groq(kunci):
    """Coba tiap key di tiap model dengan 1 detik hening: membuktikan sambungan dan modelnya benar bisa dipakai."""
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(16000)
        w.writeframes(bytes(32000))
    hasil = []
    for k in kunci:
        ok, sah, ket = False, False, []
        for model in MODEL_GROQ:
            try:
                _kirim_groq(k, model, buf.getvalue(), "hening.wav", "audio/wav")
                ok = sah = True
                ket.append(f"{model}: bisa dipakai")
            except urllib.error.HTTPError as exc:
                sah = sah or exc.code == 429  # limit habis: key-nya tetap asli
                ket.append(f"{model}: {_sebab_groq(exc)}")
            except OSError as exc:
                ket.append(f"{model}: tidak tersambung ({getattr(exc, 'reason', exc)})")
        hasil.append({"ok": ok, "sah": sah, "ket": " \u00b7 ".join(ket)})
    return hasil


def kenali_semua(antre, lokal, awan, dibatalkan, log, selesai, paralel=True):
    """antre: [(judul, mp3, berkas cache)]. Paralel: satu pekerja lokal dan satu Groq berbagi antrean.
    Normal: Groq mengerjakan semuanya, lokal baru dipakai bila Groq gagal.

    Groq yang gagal mengembalikan babnya ke antrean dan berhenti; sisanya dikerjakan lokal.
    """
    antre = collections.deque(antre)

    def kerjakan(kenal, nama, tugas):
        judul, mp3, simpan = tugas
        mulai = time.time()
        hasil = kenal(mp3)
        if not dibatalkan():  # hasil yang terpotong karena batal tidak disimpan
            simpan.write_text(json.dumps(hasil), encoding="utf-8")
            log(f"{judul}: suara dikenali {nama} dalam {time.time() - mulai:.0f} detik.")
            selesai()

    def pekerja_awan(tugas):
        while tugas and not dibatalkan():
            try:
                kerjakan(awan, "Groq", tugas)
            except Exception as exc:  # apa pun sebabnya, lokal masih bisa mengerjakannya
                antre.appendleft(tugas)
                log(f"Groq berhenti ({exc}). Sisanya dikerjakan lokal.")
                return
            try:
                tugas = antre.popleft()
            except IndexError:
                return

    def pekerja_lokal():
        while not dibatalkan():
            try:
                tugas = antre.popleft()
            except IndexError:
                return
            kerjakan(lokal, "lokal", tugas)

    utas = None
    if awan and antre:  # Groq diberi bab pertama, jadi satu bab saja tidak jatuh ke lokal
        if paralel:
            utas = threading.Thread(target=pekerja_awan, args=(antre.popleft(),), daemon=True)
            utas.start()
        else:
            pekerja_awan(antre.popleft())  # yang tersisa di antrean berarti Groq gagal
    pekerja_lokal()
    if utas:
        utas.join()
        pekerja_lokal()  # bab yang dikembalikan Groq setelah antrean lokal habis


def _kata(teks):
    return [k for k in (re.sub(r"[\W_]+", "", w) for w in teks.lower().split()) if k]


def waktu_layar(ucapan, dikenal, durasi):
    """Detik mulai tiap layar. ucapan: teks yang diucapkan per layar; dikenal: hasil kenali().

    Teks asli dicocokkan dengan kata yang dikenali; kata yang tidak cocok diperkirakan dari tetangganya.
    Mengembalikan (daftar detik, porsi kata yang cocok, jumlah layar yang waktunya hanya perkiraan).
    """
    ref, awal = [], []
    for teks in ucapan:
        awal.append(len(ref))
        ref += _kata(teks)
    dengar = [(k, mulai) for kata, mulai, _ in dikenal for k in _kata(kata)]
    titik = {}
    cocok = difflib.SequenceMatcher(None, ref, [k for k, _ in dengar], autojunk=False)
    for i, j, n in cocok.get_matching_blocks():
        for x in range(n):
            titik[i + x] = dengar[j + x][1]
    rasio = len(titik) / max(1, len(ref))
    perkiraan = sum(1 for a in awal[1:] if not any(a + x in titik for x in range(3)))
    jangkar = {**titik, 0: 0.0, len(ref): durasi}
    x = sorted(jangkar)
    detik = []
    for a in awal:
        i = bisect.bisect_right(x, a) - 1
        kiri, kanan = x[i], x[min(i + 1, len(x) - 1)]
        porsi = (a - kiri) / (kanan - kiri) if kanan > kiri else 0
        detik.append(jangkar[kiri] + porsi * (jangkar[kanan] - jangkar[kiri]))
    return detik, rasio, perkiraan


def _ke_jeda(detik, pcm):
    """Geser tiap pergantian ke jeda hening terdekat sebelum paragraf, lalu jadikan nomor bingkai."""
    import numpy as np
    data = np.frombuffer(pcm, dtype=np.int16).astype(np.float32)
    per = RATE // FPS
    energi = np.abs(data[:len(data) // per * per]).reshape(-1, per).mean(axis=1)
    bingkai = [0]
    for t in detik[1:]:
        a = max(0, int((t - 0.7) * FPS))
        jendela = energi[a:int((t + 0.1) * FPS) + 1]
        if len(jendela):
            hening = np.nonzero(jendela <= jendela.min() * 1.5 + 30)[0]
            b = a + int(hening[-1])
        else:
            b = int(t * FPS)
        bingkai.append(max(b, bingkai[-1] + 1))  # tiap layar minimal satu bingkai
    return bingkai


def buat_video_mp3(daftar_bab, tujuan, ucapan, cek_batal, dibatalkan, progres, log, pengenal=None,
                   pembuka=None, volume=None, gambar=(), detik_gambar=3, kunci_groq=(), paralel=True):
    """daftar_bab: [(judul, [paragraf], mp3)]. ucapan(teks) = teks seperti yang dibacakan (setelah kamus)."""
    pengenal = pengenal or kenali
    fon, fon_judul, fon_kecil = _fon_video()
    ffmpeg = _ffmpeg()
    tujuan = Path(tujuan)
    cache = tujuan.parent / "_cache"
    cache.mkdir(parents=True, exist_ok=True)
    kerja = folder_kerja(tujuan.parent)
    part = kerja / (tujuan.name + ".part")
    try:
        # pengenalan lambat, jadi semua bab dikenali dulu dan hasilnya disimpan sampai video jadi
        dipakai = []
        for _, _, mp3 in daftar_bab:
            info = Path(mp3).stat()
            dipakai.append(cache / (hashlib.sha1(f"{mp3}|{info.st_size}|{info.st_mtime_ns}".encode()).hexdigest() + ".json"))
        antre = [(j, mp3, simpan) for (j, _, mp3), simpan in zip(daftar_bab, dipakai) if not simpan.exists()]
        sudah = [len(daftar_bab) - len(antre)]

        def maju():
            progres(sudah[0], len(daftar_bab) + 1, f"Mengenali suara {sudah[0]}/{len(daftar_bab)} bab, bisa lama...")

        def selesai():
            sudah[0] += 1
            maju()

        maju()
        awan = functools.partial(kenali_groq, pilihan=antrean_groq(kunci_groq), log=log) if kunci_groq else None
        kenali_semua(antre, lambda mp3: pengenal(mp3, dibatalkan), awan, dibatalkan, log, selesai, paralel)
        cek_batal()
        nomor = 0
        with open(kerja / "suara.pcm", "wb") as keluar:
            halaman, total = _buka_halaman(kerja, keluar, pembuka)
            for i, (judul, paragraf, mp3) in enumerate(daftar_bab):
                cek_batal()
                progres(len(daftar_bab), len(daftar_bab) + 1, f"Menggambar halaman bab {i + 1}/{len(daftar_bab)} ({judul})")
                layar = susun_layar(judul, paragraf, fon, fon_judul)
                pcm = subprocess.run([ffmpeg, "-v", "error", "-i", str(mp3), "-f", "s16le", "-ac", "1",
                                      "-ar", str(RATE), "-"], capture_output=True, check=True,
                                     creationflags=TANPA_JENDELA).stdout
                dikenal = json.loads(dipakai[i].read_text(encoding="utf-8"))
                teks = [ucapan("\n\n".join(([judul] if l["judul"] else []) + l["teks"])) for l in layar]
                detik, rasio, perkiraan = waktu_layar(teks, dikenal, len(pcm) / 2 / RATE)
                if rasio < 0.5:
                    raise RuntimeError(f"{judul}: hanya {rasio:.0%} kata cocok dengan suaranya, video tidak dibuat. "
                                       "Pastikan MP3 bab ini memang dari teks bab yang sama.")
                log(f"{judul}: {rasio:.0%} kata cocok, {perkiraan} dari {len(layar)} layar waktunya perkiraan.")
                pcm += bytes(int(RATE * JEDA) * 2)
                pcm += bytes(-len(pcm) % BINGKAI)
                jumlah = len(pcm) // BINGKAI
                batas = _ke_jeda(detik, pcm) + [jumlah]
                for n, l in enumerate(layar):
                    gambar_layar(l, _kepala(judul, volume), fon, fon_judul, fon_kecil, kerja / f"{nomor:05d}.png")
                    halaman.append((f"{nomor:05d}.png", max(1, batas[n + 1] - batas[n]), "lembar"))
                    nomor += 1
                keluar.write(pcm)
                total += jumlah
            ekor, n = _tutup_halaman(kerja, keluar, gambar, detik_gambar, fon_kecil, log)
            halaman, total = halaman + ekor, total + n
        progres(len(daftar_bab), len(daftar_bab) + 1, "Menggabungkan video...")
        _rakit(ffmpeg, kerja, part, tujuan, halaman, total, cek_batal)
        for berkas in dipakai:  # hanya milik video ini; suara per layar yang tertunda tidak disentuh
            berkas.unlink(missing_ok=True)
        progres(len(daftar_bab) + 1, len(daftar_bab) + 1, "Video selesai")
        return nomor, total / FPS
    finally:
        part.unlink(missing_ok=True)
        shutil.rmtree(kerja, ignore_errors=True)


def folder_kerja(induk):
    """Folder sementara baru tiap kali: sisa lama yang masih terkunci proses lain tidak mengganggu."""
    for lama in induk.glob("_kerja*"):
        shutil.rmtree(lama, ignore_errors=True)
    return Path(tempfile.mkdtemp(prefix="_kerja-", dir=induk))


def buat_video(daftar_bab, tujuan, sintesis, kunci_cache, bacakan_judul, cek_batal, progres,
               pembuka=None, volume=None, gambar=(), detik_gambar=3, log=print):
    """daftar_bab: [(judul, [paragraf])]. sintesis(teks, mp3) membuat suara satu layar.

    cek_batal() melempar exception bila pengguna membatalkan. Suara per layar disimpan di _cache
    sampai video jadi, sehingga proses yang gagal di tengah bisa dilanjutkan tanpa membuat ulang.
    """
    fon, fon_judul, fon_kecil = _fon_video()
    ffmpeg = _ffmpeg()
    semua = [(judul, l) for judul, par in daftar_bab for l in susun_layar(judul, par, fon, fon_judul)]

    tujuan = Path(tujuan)
    cache = tujuan.parent / "_cache"
    cache.mkdir(parents=True, exist_ok=True)
    kerja = folder_kerja(tujuan.parent)
    part = kerja / (tujuan.name + ".part")
    try:
        dipakai = []
        with open(kerja / "suara.pcm", "wb") as pcm:
            halaman, total_bingkai = _buka_halaman(kerja, pcm, pembuka)
            for i, (judul, layar) in enumerate(semua):
                cek_batal()
                progres(i, len(semua) + 1, f"Suara layar {i + 1}/{len(semua)} ({judul})")
                ucap = ([judul] if layar["judul"] and bacakan_judul else []) + layar["teks"]
                ucap = "\n\n".join(ucap) or judul
                mp3 = cache / (hashlib.sha1(f"{kunci_cache}\n{ucap}".encode("utf-8")).hexdigest() + ".mp3")
                if not mp3.exists():
                    sintesis(ucap, mp3)
                dipakai.append(mp3)
                data = subprocess.run([ffmpeg, "-v", "error", "-i", str(mp3), "-f", "s16le", "-ac", "1",
                                       "-ar", str(RATE), "-"], capture_output=True, check=True,
                                      creationflags=TANPA_JENDELA).stdout
                data += bytes(int(RATE * JEDA) * 2)
                data += bytes(-len(data) % BINGKAI)
                pcm.write(data)
                total_bingkai += len(data) // BINGKAI
                gambar_layar(layar, _kepala(judul, volume), fon, fon_judul, fon_kecil, kerja / f"{i:05d}.png")
                halaman.append((f"{i:05d}.png", len(data) // BINGKAI, "lembar"))
            ekor, n = _tutup_halaman(kerja, pcm, gambar, detik_gambar, fon_kecil, log)
            halaman, total_bingkai = halaman + ekor, total_bingkai + n
        progres(len(semua), len(semua) + 1, "Menggabungkan video...")
        _rakit(ffmpeg, kerja, part, tujuan, halaman, total_bingkai, cek_batal)
        for mp3 in dipakai:
            mp3.unlink(missing_ok=True)
        progres(len(semua) + 1, len(semua) + 1, "Video selesai")
        return len(semua), total_bingkai / FPS
    finally:
        part.unlink(missing_ok=True)
        shutil.rmtree(kerja, ignore_errors=True)
