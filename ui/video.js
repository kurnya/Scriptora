// Tab Video, Daftar video, dan Pengaturan proyek.
let atur = null, halaman = 0, videoSibuk = false, dipilih = null, untukProyek = '';
const teksDi = (s, t) => { $(s).textContent = t; };

function hitungVideo(n) {
  if (!$('#video').hidden && stemPratinjau() !== dipratinjau) { halaman = 0; pratinjau(); }
  $('#buatvideo').textContent = n ? `Buat video (${n} bab)` : 'Buat video';
  $('#buatvideo').disabled = !n || videoSibuk;
}

function bukaTab(t) {
  // proyek lain: buang sisa tampilan proyek sebelumnya
  if (untukProyek !== id) { untukProyek = id; atur = null; dipilih = null; halaman = 0; for (const s of ['#layar', '#sampulcontoh', '#sampul']) $(s).hidden = true; teksDi('#layarke', ''); }
  if (t === 'tabvideo') { halaman = 0; pratinjau(); muatModel(); }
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

// bab yang dicentang; kalau belum ada, bab yang sedang dibuka, lalu bab pertama
let dipratinjau = '';
const stemPratinjau = () => terpilih()[0] || aktif || bar.keys().next().value || '';
async function pratinjau() {
  const stem = dipratinjau = stemPratinjau();
  if (!stem) { $('#layar').hidden = $('#sampulcontoh').hidden = true; teksDi('#layarke', 'Belum ada bab.'); return; }
  const untuk = id;
  teksDi('#pratinjaubab', bar.get(stem)?.judul || '');
  teksDi('#layarke', 'Menyiapkan…');
  try {
    const p = await invoke('pratinjau_video', {id: untuk, stem, i: halaman});
    if (untuk !== id || stem !== dipratinjau) return;
    halaman = p.i;
    $('#layar').src = p.src; $('#sampulcontoh').src = p.sampul; $('#layar').hidden = $('#sampulcontoh').hidden = false;
    teksDi('#layarke', `Halaman ${p.i + 1} dari ${p.total}`);
  } catch (e) { if (stem === dipratinjau) teksDi('#layarke', String(e)); }
}

function aturVideoSibuk(v) {
  videoSibuk = v; $('#batalvideo').hidden = !v; $('#majuvideo').hidden = !v; hitungVideo(terpilih().length);
}

async function muatDaftar() {
  const untuk = id;
  $('#rincian').hidden = $('#aturdesk').hidden = true; $('#kartuvideo').hidden = $('#kepaladaftar').hidden = false;
  $('#kartuvideo').replaceChildren(el('p', {textContent: 'Memuat…'}));
  try {
    const daftar = await invoke('daftar_video', {id: untuk});
    if (untuk !== id) return;
    $('#kartuvideo').replaceChildren(...daftar.map((v) => el('button', {className: 'kartuv', onclick: () => rincian(v)},
      el('b', {className: 'nomor', textContent: v.no, ariaLabel: `Video ${v.no}`}),
      el('span', {className: 'isiv'}, el('span', {textContent: v.file.replace(/\.mp4$/i, '')}), el('small', {textContent: `${v.bab.length} bab${v.desk ? ' · ada deskripsi' : ''}`})))));
    if (!daftar.length) $('#kartuvideo').append(el('p', {textContent: 'Belum ada video.'}));
  } catch (e) { $('#kartuvideo').replaceChildren(el('p', {textContent: String(e)})); }
}

function rincian(v) {
  dipilih = v;
  $('#kartuvideo').hidden = $('#kepaladaftar').hidden = true; $('#rincian').hidden = false; $('#sampul').hidden = true;
  teksDi('#namavideo', `Video ${v.no}: ${v.file}`); teksDi('#babvideo', v.bab.join(' · ')); teksDi('#pesandaftar', '');
  $('#judulvideo').value = v.judul; $('#desk').value = v.desk;
  $('#isi').scrollTop = 0;
}

async function salin(teks) {
  try { await navigator.clipboard.writeText(teks); teksDi('#pesandaftar', 'Tersalin.'); } catch { teksDi('#pesandaftar', 'Gagal menyalin; blok teksnya lalu tekan Ctrl+C.'); }
}

async function sampul(tegak) {
  const v = dipilih;
  teksDi('#pesandaftar', 'Membuat thumbnail…');
  try {
    const h = await invoke('buat_thumbnail', {id, no: v.no, tegak});
    if (dipilih !== v) return;
    $('#sampul').src = h.src; $('#sampul').hidden = false; teksDi('#pesandaftar', `Tersimpan: ${h.file}`);
  } catch (e) { teksDi('#pesandaftar', String(e)); }
}

const WARNA = ['latar', 'tinta', 'redup'];
const DESK = ['desk_intro', 'desk_catatan', 'desk_tagar', 'desk_link', 'desk_judul', 'desk_label_isi', 'desk_label_novel', 'desk_ajakan'];

let urutanTeks = [];
function tampilUrutan() {
  const geser = (i, j) => { [urutanTeks[i], urutanTeks[j]] = [urutanTeks[j], urutanTeks[i]]; ubahUrutan(); };
  $('#urutan').replaceChildren(...urutanTeks.map((m, i) => el('li', {},
    el('span', {textContent: `${i + 1}. ${m}`}),
    el('button', {textContent: '↑', title: 'Naikkan', ariaLabel: `Naikkan ${m}`, disabled: !i, onclick: () => geser(i, i - 1)}),
    el('button', {textContent: '↓', title: 'Turunkan', ariaLabel: `Turunkan ${m}`, disabled: i === urutanTeks.length - 1, onclick: () => geser(i, i + 1)}),
    el('button', {textContent: '✕', title: 'Keluarkan', ariaLabel: `Keluarkan ${m}`, onclick: () => { urutanTeks.splice(i, 1); ubahUrutan(); }}))));
  if (!urutanTeks.length) $('#urutan').append(el('li', {}, el('span', {textContent: 'Otomatis: Flash terbaru, sampai 3 model.'})));
}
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
$('#keaturdesk').onclick = $('#keaturdesk2').onclick = bukaAturDesk;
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
    await muatAtur(); teksDi('#pesanatur', 'Tersimpan. Lihat hasilnya di tab Video.');
  } catch (e) { teksDi('#pesanatur', String(e)); }
}

$('#buatvideo').onclick = async () => {
  const stems = terpilih();
  aturVideoSibuk(true);
  $('#majuvideo').removeAttribute('value');
  teksDi('#pesanvideo', 'Video sedang dibuat. Anda boleh tetap membaca.'); catat(`Membuat video dari ${stems.length} bab.`, 'video');
  try { await invoke('buat_video', {id, stems}); } catch (e) { aturVideoSibuk(false); teksDi('#pesanvideo', String(e)); }
};
$('#batalvideo').onclick = () => { invoke('batal_video').then(() => teksDi('#pesanvideo', 'Membatalkan…')).catch((e) => teksDi('#pesanvideo', String(e))); };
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
    v.desk = await invoke('buat_deskripsi', {id, no: v.no});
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
  teksDi('#ketmodel', 'Memuat daftar dari Google…');
  try {
    const m = await invoke('model_teks');
    $('#desk_model').replaceChildren(el('option', {value: '', textContent: '+ Tambah model…'}), ...m.map((x) => el('option', {value: x, textContent: x})));
    teksDi('#ketmodel', m.length ? `${m.length} model gratis dari Google.` : 'Tidak ada model (cek API key).');
  } catch (err) { teksDi('#ketmodel', String(err)); }
};
listen('video-maju', (e) => {
  const [i, n, ket] = e.payload;
  $('#majuvideo').max = n; $('#majuvideo').value = i; teksDi('#pesanvideo', ket);
});
listen('video-selesai', (e) => {
  aturVideoSibuk(false); teksDi('#pesanvideo', e.payload);
  if (id && !$('#daftarvideo').hidden) muatDaftar();
  // tandai bab yang sudah masuk video
  if (id) invoke('daftar_bab', {id}).then((daftar) => daftar.forEach((x) => {
    const b = bar.get(x.stem);
    if (b) { b.video = x.video; b.tombol.querySelector('small').textContent = [x.video.length ? `▶ Video ${x.video.join(', ')}` : '', x.status === 'mp3' ? 'MP3' : ''].filter(Boolean).join(' · '); }
  })).catch(() => {});
});
