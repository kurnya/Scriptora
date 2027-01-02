// Tab Video, Daftar video, dan Pengaturan proyek.
let atur = null, halaman = 0, videoSibuk = false, dipilih = null, untukProyek = '';
const teksDi = (s, t) => { $(s).textContent = t; };

function hitungVideo(n) {
  if (!$('#video').hidden && stemPratinjau() !== dipratinjau) { halaman = 0; pratinjau(); }
  $('#buatvideo').textContent = n ? `Buat video (${n} bab)` : 'Buat video';
  $('#buatvideo').disabled = !n || videoSibuk;
  hitungBatch();
}

// batch: beberapa video berurutan, satu per satu
let batch = null;
const nomorBab = (b) => +(b.judul.match(/^Chapter\s+(\d+)/i)?.[1] ?? NaN);
function susunBatch(daftar, dari, sampai, per) {
  const bab = daftar.filter((b) => !Number.isNaN(nomorBab(b)));
  const a = bab.findIndex((b) => nomorBab(b) === dari);
  const z = bab.findIndex((b, i) => i >= a && nomorBab(b) === sampai);
  if (a < 0 || z < 0 || !Number.isInteger(per) || per < 1) return null;
  const semua = [];
  for (let i = a; i <= z; i += per) semua.push(bab.slice(i, Math.min(i + per, z + 1)));
  const kelompok = semua.filter((k) => !k.every((b) => b.video.length));
  return {kelompok, dilewati: semua.length - kelompok.length};
}
const rencana = () => susunBatch([...bar.values()], +$('#batchdari').value, +$('#batchsampai').value, +$('#batchper').value);
const sebut = (k) => k.length > 1 ? `${nomorBab(k[0])}-${nomorBab(k.at(-1))}` : `${nomorBab(k[0])}`;
// tulis=false: hanya tombolnya, agar hasil batch terakhir tidak tertimpa
function hitungBatch(tulis) {
  if (batch) return;
  const r = rencana(), n = r ? r.kelompok.length : 0;
  $('#buatbatch').disabled = !n || videoSibuk;
  if (!tulis || !$('#batchdari').value || !$('#batchsampai').value) return;
  if (!r) return teksDi('#ketbatch', 'Chapter itu tidak ada di daftar, atau urutannya terbalik.');
  const tanpa = r.kelompok.flat().filter((b) => b.status !== 'mp3').length;
  teksDi('#ketbatch', [`${n} video`, n && `Chapter ${sebut(r.kelompok[0])}${n > 1 ? ` sampai ${sebut(r.kelompok[n - 1])}` : ''}`,
    r.dilewati && `${r.dilewati} dilewati (sudah ada)`, tanpa && `${tanpa} bab belum punya MP3, videonya akan gagal`].filter(Boolean).join(' · '));
}
for (const s of ['#batchdari', '#batchsampai', '#batchper']) $(s).oninput = () => hitungBatch(true);

async function lanjutBatch() {
  const k = batch.kelompok[batch.ke];
  if (!k) return akhiriBatch('Batch selesai');
  const stems = k.map((b) => b.stem);
  aturVideoSibuk(true);
  $('#majuvideo').removeAttribute('value');
  teksDi('#ketbatch', `Video ${batch.ke + 1} dari ${batch.kelompok.length}: Chapter ${sebut(k)}`);
  catat(`Batch ${batch.ke + 1}/${batch.kelompok.length}: Chapter ${sebut(k)}.`, 'video');
  try { mulaiVideo = Date.now(); await invoke('buat_video', {id: batch.id, stems}); } catch (e) { akhiriBatch(`Batch berhenti: ${e}`); aturVideoSibuk(false); }
}
function akhiriBatch(sebab) {
  const {jadi, gagal} = batch;
  batch = null;
  const t = `${sebab}. ${jadi} video jadi${gagal.length ? `, gagal: Chapter ${gagal.join(', ')} (lihat Log, tab Buat Video)` : ''}.`;
  teksDi('#ketbatch', t); catat(t, 'video');
}
$('#buatbatch').onclick = () => {
  batch = {id, kelompok: rencana().kelompok, ke: 0, jadi: 0, gagal: []};
  $('#buatbatch').disabled = true;
  lanjutBatch();
};

function bukaTab(t) {
  if (t === 'tabcerita') bukaCerita('');
  hentikanVideo();
  // proyek lain: buang sisa tampilan proyek sebelumnya
  if (untukProyek !== id) { untukProyek = id; atur = null; dipilih = null; halaman = 0; for (const s of ['#layar', '#sampulcontoh', '#sampul']) $(s).hidden = true; teksDi('#layarke', ''); }
  if (t === 'tabvideo') { halaman = 0; simpanan = null; pratinjau(); muatModel(); cekGpu(); cekGroq(); }
  if (t === 'tabdaftar') muatDaftar();
  if (t === 'tabatur') muatAtur();
}

let daftarModel = [];
async function muatModel() {
  try {
    const m = await invoke('model_whisper', {id});
    daftarModel = m.daftar;
    $('#modelwhisper').replaceChildren(el('option', {value: '', textContent: 'Otomatis (terbesar yang ada)'}),
      ...daftarModel.map((x) => el('option', {value: x.id, textContent: `${x.label} · ${x.mb} MB${x.jalur ? ' · sudah ada' : ''}`})));
    $('#modelwhisper').value = m.pilih;
    document.querySelector(`#modegroq input[value="${m.mode === 'normal' ? 'normal' : 'paralel'}"]`).checked = true;
    ketModel();
  } catch (e) { teksDi('#ketmodel', String(e)); }
}
function ketModel() {
  const x = daftarModel.find((m) => m.id === $('#modelwhisper').value);
  teksDi('#ketmodel', !x ? '' : `${x.catatan}. ${x.jalur ? `Dipakai dari: ${x.jalur}` : 'Belum ada di komputer ini; diunduh saat menekan Buat video.'}`);
}
$('#modelwhisper').onchange = async () => {
  ketModel();
  try { await invoke('pilih_model', {model: $('#modelwhisper').value}); } catch (e) { teksDi('#ketmodel', String(e)); }
};

// hasil: dari periksa_groq, berurutan sesuai daftar key
const barisHasil = (h) => h.ket.split(' · ').map((t) => el('small', {textContent: `${t.endsWith('bisa dipakai') ? '✓' : '✗'} ${t}`}));
async function cekGroq(hasil = []) {
  try {
    const akhir = await invoke('kunci_groq');
    $('#periksagroq').hidden = !akhir.length;
    $('#modegroq').disabled = !akhir.length;
    $('#daftargroq').replaceChildren(...akhir.map((k, i) => el('li', {},
      el('code', {textContent: `Key ••••${k}`}),
      el('button', {type: 'button', textContent: 'Hapus', ariaLabel: `Hapus key Groq ${k}`, onclick: (e) => {
        if (e.target.textContent === 'Hapus') { e.target.textContent = 'Yakin hapus?'; return; }
        ubahGroq('hapus_kunci_groq', {i});
      }}),
      ...(hasil[i] ? barisHasil(hasil[i]) : []))));
    teksDi('#ketgroq', akhir.length ? 'Audio bab yang dikerjakan Groq dikirim ke server Groq.'
      : 'Belum ada key: semua bab dikerjakan di komputer ini. Buat key gratis di console.groq.com.');
  } catch (e) { teksDi('#ketgroq', String(e)); }
}
async function ubahGroq(perintah, arg) {
  try { await invoke(perintah, arg); await cekGroq(); } catch (e) { teksDi('#ketgroq', String(e)); }
}
// key baru dites dulu; hanya yang diakui Groq yang disimpan
$('#formgroq').onsubmit = async (e) => {
  e.preventDefault();
  const kunci = $('#kuncigroq').value.trim(), tombol = $('#formgroq button');
  if (!kunci || tombol.disabled) return;
  tombol.disabled = true;
  teksDi('#ketgroq', 'Mengetes key...');
  try {
    const h = await invoke('periksa_groq', {id, kunci});
    if (h.length !== 1 || !h[0].sah) { teksDi('#ketgroq', `Key tidak disimpan. ${h[0]?.ket || 'Tempel satu key saja.'}`); return; }
    const baru = await invoke('tambah_kunci_groq', {kunci});
    $('#kuncigroq').value = '';
    await cekGroq();
    teksDi('#ketgroq', `${baru ? 'Key disimpan' : 'Key itu sudah ada'}. ${h[0].ket}`);
  } catch (err) { teksDi('#ketgroq', String(err)); } finally { tombol.disabled = false; }
};
$('#periksagroq').onclick = async () => {
  $('#periksagroq').disabled = true;
  teksDi('#ketgroq', 'Memeriksa key...');
  try { await cekGroq(await invoke('periksa_groq', {id})); } catch (e) { teksDi('#ketgroq', String(e)); } finally { $('#periksagroq').disabled = false; }
};
$('#modegroq').onchange = async (e) => {
  try { await invoke('pilih_mode', {mode: e.target.value}); } catch (err) { teksDi('#ketgroq', String(err)); }
};

async function cekGpu() {
  const ada = await invoke('cek_gpu').catch(() => false);
  $('#pasanggpu').hidden = ada;
  if (ada) teksDi('#ketgpu', '✓ GPU sudah terpasang. Whisper memakai kartu grafis (Vulkan).');
}

$('#pasanggpu').onclick = async () => {
  $('#pasanggpu').disabled = true;
  teksDi('#ketgpu', 'Mengompilasi, bisa 5-15 menit. Lihat kemajuannya di Log, tab Buat Video.');
  try { teksDi('#ketgpu', await proses('pemasangan GPU', 'video', () => invoke('pasang_gpu'))); } catch (e) { teksDi('#ketgpu', String(e)); } finally { $('#pasanggpu').disabled = false; cekGpu(); }
};

// bab yang dicentang; kalau belum ada, bab yang sedang dibuka, lalu bab pertama
let dipratinjau = '';
const stemPratinjau = () => terpilih()[0] || aktif || bar.keys().next().value || '';
// halaman yang sudah digambar untuk satu bab
let simpanan = null, sedangAmbil = '';
async function ambilHalaman(untuk, stem, i) {
  const p = await invoke('pratinjau_video', {id: untuk, stem, i});
  const kunci = `${untuk}/${stem}`;
  if (simpanan?.kunci !== kunci) simpanan = {kunci, src: new Map()};
  for (const [j, src] of Object.entries(p.lain || {})) simpanan.src.set(+j, src);
  simpanan.src.set(p.i, p.src); simpanan.total = p.total; simpanan.sampul = p.sampul;
  return p;
}
function tampilHalaman(i) {
  $('#layar').src = simpanan.src.get(i); $('#sampulcontoh').src = simpanan.sampul; $('#layar').hidden = $('#sampulcontoh').hidden = false;
  teksDi('#layarke', `Halaman ${i + 1} dari ${simpanan.total}`);
}
async function pratinjau() {
  if (!$('#kotakpratinjau').open) return; // terlipat: tidak perlu menggambar halaman
  const stem = dipratinjau = stemPratinjau();
  if (!stem) { $('#layar').hidden = $('#sampulcontoh').hidden = true; teksDi('#layarke', 'Belum ada bab.'); return; }
  const untuk = id, masihSama = () => untuk === id && stem === dipratinjau;
  teksDi('#pratinjaubab', bar.get(stem)?.judul || '');
  if (simpanan?.kunci === `${untuk}/${stem}`) halaman = Math.min(halaman, simpanan.total - 1);
  try {
    if (simpanan?.kunci === `${untuk}/${stem}` && simpanan.src.has(halaman)) {
      tampilHalaman(halaman);
      // hampir di ujung simpanan: siapkan berikutnya di belakang layar
      const depan = Math.min(simpanan.total - 1, halaman + 3);
      if (!simpanan.src.has(depan) && sedangAmbil !== simpanan.kunci) {
        sedangAmbil = simpanan.kunci;
        try { await ambilHalaman(untuk, stem, depan); } finally { sedangAmbil = ''; }
      }
      return;
    }
    teksDi('#layarke', 'Menyiapkan…');
    const diminta = halaman, p = await ambilHalaman(untuk, stem, diminta);
    if (!masihSama() || halaman !== diminta) return;
    halaman = p.i;
    tampilHalaman(halaman);
  } catch (e) { if (masihSama()) teksDi('#layarke', String(e)); }
}

function aturVideoSibuk(v) {
  videoSibuk = v; $('#batalvideo').hidden = !v; $('#majuvideo').hidden = !v; hitungVideo(terpilih().length);
}

let semuaVideo = [], lihatTerbit = false;
// Video panjang dianggap sudah publish setelah dicentang di YouTube.
const terbit = (v) => Boolean(v.yt);
function tampilDaftar() {
  const arah = ingat('urutvideo') === 'baru' ? -1 : 1;
  $('#urutvideo').value = arah < 0 ? 'baru' : 'lama';
  const isi = semuaVideo.filter((v) => terbit(v) === lihatTerbit).sort((a, b) => arah * (a.urut - b.urut)), sudah = semuaVideo.filter(terbit).length;
  for (const [s, ya, nama, n] of [['#belumpublish', false, 'Belum publish', semuaVideo.length - sudah], ['#sudahpublish', true, 'Sudah publish', sudah]]) {
    teksDi(s, `${nama} (${n})`); $(s).setAttribute('aria-pressed', lihatTerbit === ya);
  }
  $('#kartuvideo').replaceChildren(...isi.map((v) => el('button', {className: 'kartuv', onclick: () => rincian(v)},
    el('b', {className: 'nomor', textContent: v.urut, ariaLabel: `Video ${v.urut}`}),
    el('span', {className: 'isiv'}, el('span', {textContent: v.file.replace(/\.mp4$/i, '')}), el('small', {textContent: `${v.bab.length} bab${v.desk ? ' · ada deskripsi' : ''}`})),
    ...[['yt', 'YouTube', 'yticon.webp']].filter(([k]) => v[k]).map(([, nama, ikon]) => el('img', {className: 'lencana', src: ikon, alt: `Sudah di ${nama}`, title: `Sudah di ${nama}`})))));
  if (!isi.length) $('#kartuvideo').append(el('p', {textContent: !semuaVideo.length ? 'Belum ada video.' : lihatTerbit ? 'Belum ada yang dicentang di YouTube.' : 'Semua video sudah publish.'}));
}
$('#urutvideo').onchange = (e) => { simpan('urutvideo', e.target.value); tampilDaftar(); };
$('#belumpublish').onclick = () => { lihatTerbit = false; tampilDaftar(); };
$('#sudahpublish').onclick = () => { lihatTerbit = true; tampilDaftar(); };
async function muatDaftar() {
  hentikanVideo();
  const untuk = id;
  $('#rincian').hidden = $('#aturdesk').hidden = true; $('#kartuvideo').hidden = $('#kepaladaftar').hidden = false;
  $('#kartuvideo').replaceChildren(el('p', {textContent: 'Memuat…'}));
  try {
    const daftar = await invoke('daftar_video', {id: untuk});
    if (untuk !== id) return;
    semuaVideo = daftar; tampilDaftar();
  } catch (e) { $('#kartuvideo').replaceChildren(el('p', {textContent: String(e)})); }
}

// berkas dilepas saat ditinggalkan, supaya Windows tidak menguncinya waktu video dibuat ulang
function hentikanVideo() {
  const p = $('#pemutarvideo');
  p.pause(); p.removeAttribute('src'); p.load(); p.hidden = true;
}
async function muatPemutar(v) {
  hentikanVideo();
  try {
    const jalur = await invoke('putar_video', {id, no: v.no});
    if (dipilih !== v || $('#rincian').hidden) return;
    $('#pemutarvideo').src = window.__TAURI__.core.convertFileSrc(jalur);
    $('#pemutarvideo').hidden = false;
  } catch (e) { teksDi('#pesandaftar', String(e)); }
}
$('#pemutarvideo').onplay = () => $('#audio').pause();
$('#audio').addEventListener('play', () => $('#pemutarvideo').pause());
$('#kembali').addEventListener('click', hentikanVideo);

function rincian(v) {
  dipilih = v;
  $('#kartuvideo').hidden = $('#kepaladaftar').hidden = true; $('#rincian').hidden = false; $('#sampul').hidden = true;
  teksDi('#namavideo', `Video ${v.urut}: ${v.file}`); teksDi('#babvideo', v.bab.join(' · ')); teksDi('#pesandaftar', '');
  $('#judulvideo').value = v.judul; $('#desk').value = v.desk;
  $('#sudahyt').checked = v.yt; $('#sudahtt').checked = v.tt;
  pilihPlatform($('#pilihtiktok').getAttribute('aria-pressed') === 'true');
  $('#isi').scrollTop = 0;
  muatPemutar(v);
}

function hitungTiktok() { teksDi('#hitungtiktok', `${$('#tiktok').value.length} / 2200 karakter`); }

// Disusun dari judul dan poin ringkasan YouTube, tanpa memanggil AI lagi.
async function susunTiktok() {
  const v = dipilih;
  try {
    const {deskripsi: d} = await invoke('info_proyek', {id});
    if (dipilih !== v) return;
    const poin = $('#desk').value.split('\n').filter((b) => b.trim().startsWith('•')).slice(0, 2).join('\n');
    const tagar = ((d.desk_tagar_tiktok || d.desk_tagar || '').match(/#[^\s#]+/g) || []).slice(0, 5).join(' ');
    $('#tiktok').value = [v.judul, poin, (d.desk_catatan || '').trim(), tagar].filter(Boolean).join('\n\n');
    hitungTiktok(); teksDi('#pesandaftar', poin ? '' : 'Buat deskripsi YouTube dulu agar ringkasan bab ikut masuk, lalu tekan Susun ulang.');
  } catch (e) { teksDi('#pesandaftar', String(e)); }
}

function pilihPlatform(tiktok) {
  $('#pilihtiktok').setAttribute('aria-pressed', tiktok); $('#pilihyoutube').setAttribute('aria-pressed', !tiktok);
  $('#isitiktok').hidden = !tiktok; $('#isiyoutube').hidden = tiktok;
  teksDi('#pesandaftar', '');
  if (!tiktok) return;
  $('#tiktok').value = dipilih.tiktok || ''; hitungTiktok();
  if (!dipilih.tiktok) susunTiktok();
}
for (const k of ['yt', 'tt']) $('#sudah' + k).onchange = async (e) => {
  const v = dipilih, sudah = e.target.checked;
  try { await invoke('tandai_unggah', {id, no: v.no, tiktok: k === 'tt', sudah}); v[k] = sudah; teksDi('#pesandaftar', 'Tersimpan.'); } catch (err) { e.target.checked = !sudah; teksDi('#pesandaftar', String(err)); }
};
$('#pilihyoutube').onclick = () => pilihPlatform(false);
// Teks biasa = lokasi video (bisa Ctrl+V manual); data untuk ekstensi diselipkan di bagian HTML.
async function salinUnggah(tiktok, file, judul, desk, playlist = '', thumbnail = '', publikasi = 'public', jadwal = '') {
  const data = {scriptora: 2, platform: tiktok ? 'tiktok' : 'youtube', file, judul, desk, playlist, thumbnail, publikasi, jadwal};
  const kode = btoa(String.fromCharCode(...new TextEncoder().encode(JSON.stringify(data))));
  const sebagai = (teks, type) => new Blob([teks], {type});
  try {
    await navigator.clipboard.write([new ClipboardItem({'text/plain': sebagai(file, 'text/plain'), 'text/html': sebagai(`<span>SCRIPTORA:${kode}</span>`, 'text/html')})]);
    return 'Ekstensi akan mengisi halaman upload. Tanpa ekstensi: Pilih file, Ctrl+V, Enter.';
  } catch { return `Gagal menyalin. Salin sendiri: ${file}`; }
}

// nama playlist YouTube dari volume bab, mis. "[SHORT] LOTM Volume 1 : Clown"; kosong kalau datanya kurang
async function namaPlaylist(untuk, jenis, stem) {
  const singkat = (await invoke('info_proyek', {id: untuk})).deskripsi.desk_singkatan?.trim();
  const vol = (bar.get(stem)?.vol || '').match(/^Volume\s+(\d+)\s*:\s*(.+)$/i);
  return singkat && vol ? `[${jenis}] ${singkat} Volume ${vol[1]} : ${vol[2].trim()}` : '';
}

function gantiNamaBerkas(jalur, nama) { return jalur.replace(/[^\\/]*$/, nama); }

async function unggah(tiktok) {
  try {
    let jalur = await invoke('putar_video', {id, no: dipilih.no});
    if (jalur.includes('\\')) jalur = jalur.replaceAll('/', '\\'); // kotak "Pilih file" Windows menolak garis miring
    let thumbnail = '';
    if (!tiktok) {
      const h = await invoke('buat_thumbnail', {id, no: dipilih.no, tegak: false});
      thumbnail = gantiNamaBerkas(jalur, h.file);
    }
    teksDi('#ketunggah', await salinUnggah(tiktok, jalur,
      tiktok ? '' : $('#judulvideo').value, $(tiktok ? '#tiktok' : '#desk').value,
      tiktok ? '' : await namaPlaylist(id, 'Audio Book', dipilih.stems?.[0] || ''), thumbnail,
      tiktok ? 'public' : $('#caraunggahyoutube').value,
      tiktok ? '' : $('#jadwaluploadyoutube').value));
    await invoke('buka_unggah', {tiktok});
    // langsung ditandai; kalau batal diunggah, hilangkan centangnya sendiri
    const c = $(tiktok ? '#sudahtt' : '#sudahyt');
    if (!c.checked) { c.checked = true; await c.onchange({target: c}); }
  } catch (e) { teksDi('#ketunggah', String(e)); }
}
$('#keyt').onclick = () => unggah(false);
$('#kett').onclick = () => unggah(true);
$('#pilihtiktok').onclick = () => pilihPlatform(true);
$('#caraunggahyoutube').onchange = () => { $('#waktunggahyoutube').hidden = $('#caraunggahyoutube').value !== 'schedule'; };
$('#tiktok').oninput = hitungTiktok;
$('#susuntiktok').onclick = susunTiktok;
$('#salintiktok').onclick = () => salin($('#tiktok').value);
$('#simpantiktok').onclick = async () => {
  const v = dipilih, teks = $('#tiktok').value;
  try { await invoke('simpan_desk', {id, no: v.no, teks, tiktok: true}); v.tiktok = teks; teksDi('#pesandaftar', 'Tersimpan.'); } catch (e) { teksDi('#pesandaftar', String(e)); }
};

async function salin(teks) {
  try { await navigator.clipboard.writeText(teks); teksDi('#pesandaftar', 'Tersalin.'); } catch { teksDi('#pesandaftar', 'Gagal menyalin; blok teksnya lalu tekan Ctrl+C.'); }
}

async function sampul(tegak) {
  const v = dipilih;
  teksDi('#pesandaftar', 'Membuat thumbnail…');
  try {
    const h = await proses(`thumbnail video ${v.no}`, 'video', () => invoke('buat_thumbnail', {id, no: v.no, tegak}));
    if (dipilih !== v) return;
    $('#sampul').src = h.src; $('#sampul').hidden = false; teksDi('#pesandaftar', `Tersimpan: ${h.file}`);
  } catch (e) { teksDi('#pesandaftar', String(e)); }
}

const WARNA = ['latar', 'tinta', 'redup'];
const DESK = ['desk_intro', 'desk_catatan', 'desk_tagar', 'desk_tagar_tiktok', 'desk_tagar_short', 'desk_link', 'desk_judul', 'desk_label_isi', 'desk_label_novel', 'desk_ajakan', 'desk_singkatan'];

let urutanTeks = [];
function daftarUrutan(ol, urut, ubah, kosong) {
  const geser = (i, j) => { [urut[i], urut[j]] = [urut[j], urut[i]]; ubah(); };
  $(ol).replaceChildren(...urut.map((m, i) => el('li', {},
    el('span', {textContent: `${i + 1}. ${m}`}),
    el('button', {textContent: '↑', title: 'Naikkan', ariaLabel: `Naikkan ${m}`, disabled: !i, onclick: () => geser(i, i - 1)}),
    el('button', {textContent: '↓', title: 'Turunkan', ariaLabel: `Turunkan ${m}`, disabled: i === urut.length - 1, onclick: () => geser(i, i + 1)}),
    el('button', {textContent: '✕', title: 'Keluarkan', ariaLabel: `Keluarkan ${m}`, onclick: () => { urut.splice(i, 1); ubah(); }}))));
  if (!urut.length) $(ol).append(el('li', {}, el('span', {textContent: kosong})));
}
const tampilUrutan = () => daftarUrutan('#urutan', urutanTeks, ubahUrutan, 'Otomatis: Flash terbaru, sampai 3 model.');
function ubahUrutan() { tampilUrutan(); teksDi('#pesandesk', 'Tekan Simpan pengaturan.'); }
$('#desk_model').onchange = () => {
  const m = $('#desk_model').value;
  $('#desk_model').value = '';
  if (m && !urutanTeks.includes(m)) { urutanTeks.push(m); ubahUrutan(); }
};

function isiAtur() {
  const t = atur.tampilan, d = atur.deskripsi;
  for (const k of [...WARNA, 'nama_tanda', 'detik_gambar']) $('#' + k).value = t[k];
  $('#nama_tanda').placeholder = atur.nama_pena ? `Ikut profil: ${atur.nama_pena}` : 'Ikut profil';
  teksDi('#ketmaskot', atur.maskot ? 'Khusus proyek ini' : 'Ikut profil');
  teksDi('#ketsampul', atur.sampul ? 'Gambar sendiri' : '');
  $('#fon').replaceChildren(el('option', {value: '', textContent: 'Georgia (bawaan)'}), ...atur.fon.map(([nama, berkas]) => el('option', {value: berkas, textContent: nama})));
  $('#fon').value = t.fon;
  for (const k of DESK) $('#' + k).value = d[k] || '';
  $('#desk_sertakan_link').checked = d.desk_sertakan_link;
  urutanTeks = d.desk_urutan?.length ? [...d.desk_urutan] : d.desk_model ? [d.desk_model] : [];
  tampilUrutan();
  jadwalPratinjau(0);
}

function isianTampilan() {
  const t = {...atur.tampilan, fon: $('#fon').value, nama_tanda: $('#nama_tanda').value.trim(), detik_gambar: Math.max(0, Math.min(30, +$('#detik_gambar').value || 0))};
  for (const k of WARNA) t[k] = $('#' + k).value;
  return t;
}

// ditunda sebentar: memilih warna memicu banyak perubahan, sedangkan tiap pratinjau menjalankan mesin
let tundaPratinjau = 0, urutPratinjau = 0;
function jadwalPratinjau(tunda = 400) {
  clearTimeout(tundaPratinjau);
  tundaPratinjau = setTimeout(pratinjauAtur, tunda);
}

async function pratinjauAtur() {
  if (!atur || $('#atur').hidden) return;
  const stem = stemPratinjau(), untuk = id, urut = ++urutPratinjau;
  $('#aturlayar').hidden = $('#atursampul').hidden = !stem;
  if (!stem) { teksDi('#ketpratinjau', 'Belum ada bab.'); return; }
  teksDi('#ketpratinjau', 'Menyiapkan…');
  try {
    const p = await invoke('pratinjau_video', {id: untuk, stem, i: 0, tampilan: isianTampilan()});
    if (untuk !== id || urut !== urutPratinjau) return;
    $('#aturlayar').src = p.src; $('#atursampul').src = p.sampul;
    teksDi('#ketpratinjau', bar.get(stem)?.judul || '');
  } catch (e) { if (urut === urutPratinjau) teksDi('#ketpratinjau', String(e)); }
}
for (const k of ['latar', 'tinta', 'redup', 'fon', 'nama_tanda']) $('#' + k).addEventListener('input', () => jadwalPratinjau());

async function muatAtur() {
  const untuk = id;
  try {
    const h = await invoke('info_proyek', {id: untuk});
    if (untuk !== id) return;
    atur = h; isiAtur(); teksDi('#pesanatur', '');
  } catch (e) { atur = null; teksDi('#pesanatur', String(e)); }
}

async function bukaAturDesk() {
  await muatAtur();
  for (const s of ['#rincian', '#kartuvideo', '#kepaladaftar']) $(s).hidden = true;
  $('#aturdesk').hidden = false; teksDi('#pesandesk', atur ? '' : 'Pengaturan tidak bisa dibaca.'); $('#isi').scrollTop = 0;
  if (atur) $('#muatmodel').click();
}
$('#keaturdesk').onclick = $('#keaturdesk2').onclick = $('#keaturdesk3').onclick = bukaAturDesk;
$('#tutupaturdesk').onclick = muatDaftar;
$('#simpandeskatur').onclick = async () => {
  teksDi('#pesandesk', await simpanAtur() ? 'Tersimpan.' : $('#pesanatur').textContent);
};

async function simpanAtur() {
  if (!atur) return false;
  const tampilan = isianTampilan();
  const deskripsi = {...atur.deskripsi, desk_sertakan_link: $('#desk_sertakan_link').checked, desk_model: '', desk_urutan: [...urutanTeks]};
  for (const k of DESK) deskripsi[k] = $('#' + k).value;
  try {
    await invoke('simpan_proyek', {id, tampilan, deskripsi});
    atur.tampilan = tampilan; atur.deskripsi = deskripsi; teksDi('#pesanatur', 'Tersimpan.');
    return true;
  } catch (e) { teksDi('#pesanatur', String(e)); return false; }
}

async function gambar(jenis, hapus) {
  // simpan isian lain dulu supaya tidak hilang saat dimuat ulang
  if (!await simpanAtur()) return;
  try {
    await invoke('gambar_proyek', {id, jenis, hapus});
    await muatAtur(); teksDi('#pesanatur', 'Tersimpan. Lihat hasilnya di tab Buat Video.');
  } catch (e) { teksDi('#pesanatur', String(e)); }
}

$('#buatvideo').onclick = async () => {
  const stems = terpilih();
  aturVideoSibuk(true);
  $('#majuvideo').removeAttribute('value');
  teksDi('#pesanvideo', 'Video sedang dibuat. Anda boleh tetap membaca.'); catat(`Membuat video dari ${stems.length} bab.`, 'video');
  try { mulaiVideo = Date.now(); await invoke('buat_video', {id, stems}); lepasCentang(stems); } catch (e) { aturVideoSibuk(false); teksDi('#pesanvideo', String(e)); }
};
$('#batalvideo').onclick = () => { if (batch) akhiriBatch('Batch dibatalkan'); invoke('batal_video').then(() => teksDi('#pesanvideo', 'Membatalkan…')).catch((e) => teksDi('#pesanvideo', String(e))); };
$('#kotakpratinjau').ontoggle = pratinjau;
$('#sebelum').onclick = () => { halaman = Math.max(0, halaman - 1); pratinjau(); };
$('#sesudah').onclick = () => { halaman += 1; pratinjau(); };
$('#foldervideo').onclick = () => invoke('buka_video', {id}).catch((e) => catat(String(e), 'video'));
$('#kedaftar').onclick = muatDaftar;
$('#salinjudul').onclick = () => salin($('#judulvideo').value);
$('#salindesk').onclick = () => salin($('#desk').value);
$('#simpandesk').onclick = async () => {
  try { await invoke('simpan_desk', {id, no: dipilih.no, teks: $('#desk').value}); dipilih.desk = $('#desk').value; teksDi('#pesandaftar', 'Tersimpan.'); } catch (e) { teksDi('#pesandaftar', String(e)); }
};
$('#buatdesk').onclick = async () => {
  const v = dipilih;
  $('#buatdesk').disabled = true;
  teksDi('#pesandaftar', 'Meringkas bab… bisa beberapa menit. Anda boleh pindah tab.');
  try {
    v.desk = await proses(`deskripsi video ${v.no}`, 'deskripsi', () => invoke('buat_deskripsi', {id, no: v.no}));
    if (dipilih === v) { $('#desk').value = v.desk; teksDi('#pesandaftar', 'Deskripsi jadi dan tersimpan.'); }
  } catch (e) { teksDi('#pesandaftar', String(e)); catat(String(e), 'deskripsi'); } finally { $('#buatdesk').disabled = false; }
};
$('#sampultegak').onclick = () => sampul(true);
$('#sampullebar').onclick = () => sampul(false);
$('#simpanatur').onclick = simpanAtur;
$('#pilihlatar').onclick = (e) => { e.preventDefault(); gambar('latar', false); };
$('#hapuslatar').onclick = (e) => { e.preventDefault(); gambar('latar', true); };
$('#pilihsampul').onclick = (e) => { e.preventDefault(); gambar('sampul', false); };
$('#hapussampul').onclick = (e) => { e.preventDefault(); gambar('sampul', true); };
$('#pilihmaskot').onclick = (e) => { e.preventDefault(); gambar('maskot', false); };
$('#hapusmaskot').onclick = (e) => { e.preventDefault(); gambar('maskot', true); };
$('#warnabawaan').onclick = () => { $('#latar').value = '#f6f3ec'; $('#tinta').value = '#2b302d'; $('#redup').value = '#7a7f78'; teksDi('#pesanatur', 'Tekan Simpan pengaturan.'); jadwalPratinjau(); };
$('#muatmodel').onclick = async (e) => {
  e.preventDefault();
  teksDi('#ketmodelteks', 'Memuat daftar dari Google…');
  try {
    const m = await invoke('model_teks');
    $('#desk_model').replaceChildren(el('option', {value: '', textContent: '+ Tambah model…'}), ...m.map((x) => el('option', {value: x, textContent: x})));
    teksDi('#ketmodelteks', m.length ? `${m.length} model gratis dari Google.` : 'Tidak ada model (cek API key).');
  } catch (err) { teksDi('#ketmodelteks', String(err)); }
};
let mulaiVideo = 0;
listen('video-maju', (e) => {
  const [i, n, ket] = e.payload;
  $('#majuvideo').max = n; $('#majuvideo').value = i; teksDi('#pesanvideo', ket);
  catatMaju('video', ket, i, n);
});
listen('video-selesai', async (e) => {
  teksDi('#pesanvideo', e.payload);
  if (mulaiVideo) { catat(`${e.payload.startsWith('Video selesai') ? '✔ SELESAI' : '✖ BERHENTI'} proses video (${lama(Date.now() - mulaiVideo)})`, 'video'); mulaiVideo = 0; }
  if (id && !$('#daftarvideo').hidden && !$('#kartuvideo').hidden) muatDaftar();
  // tandai bab yang sudah masuk video
  if (id) await invoke('daftar_bab', {id}).then((daftar) => daftar.forEach((x) => {
    const b = bar.get(x.stem);
    if (b) { Object.assign(b, {video: x.video, status: x.status, suara: x.suara}); b.tombol.querySelector('small').textContent = tandaBab(b); }
  })).catch(() => {});
  if (!batch) return aturVideoSibuk(false);
  if (e.payload.startsWith('Video selesai')) batch.jadi++; else batch.gagal.push(sebut(batch.kelompok[batch.ke]));
  batch.ke++;
  await lanjutBatch();
  if (!batch) aturVideoSibuk(false);
});
