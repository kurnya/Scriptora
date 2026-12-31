// Tab "Buat suara" dan jendela log. Memakai $, el, invoke, listen, id, bar dari app.js.
let cfg = null, info = null, sibuk = false;
const pesan = (t) => { $('#pesan').textContent = t; };
const terpilih = () => [...document.querySelectorAll('.pilih:checked')].map((c) => c.value);
const CENTANG = ['bacakan_judul', 'pakai_kamus', 'buat_ulang'];

function hitung() {
  const n = terpilih().length;
  $('#buat').textContent = n ? `Buat MP3 (${n} bab)` : 'Buat MP3';
  $('#buat').disabled = !n || sibuk;
  hitungVideo(n);
  $('#hapuscentang').hidden = !n;
  $('#hapuscentang').textContent = `Hapus centang (${n})`;
}

// sesudah proses dimulai: lepas centang bab yang sudah dikirim
function lepasCentang(stems) {
  for (const c of document.querySelectorAll('.pilih:checked')) if (stems.includes(c.value)) c.checked = false;
  for (const c of document.querySelectorAll('#daftarbab summary input')) if (!c.closest('details').querySelector('.pilih:checked')) c.checked = false;
  hitung();
}

async function muatSuara(kamusJuga = true) {
  const untuk = id;
  try {
    const hasil = await invoke('info_suara', {id: untuk});
    if (untuk !== id) return;
    info = hasil; cfg = hasil.cfg; aturSibuk(hasil.jalan);
    $('#pilihsuara').value = cfg.suara;
    $('#kecepatan').value = cfg.kecepatan;
    for (const k of CENTANG) $('#' + k).checked = cfg[k];
    if (kamusJuga) $('#kamus').value = info.kamus;
    tampilKunci(); tampilModel(); pesan('Centang bab di daftar kiri.');
  } catch (e) { cfg = null; pesan(String(e)); }
}

async function simpanCfg() {
  if (!cfg) return;
  try { await invoke('simpan_suara', {id, cfg}); } catch (e) { pesan(String(e)); }
}

async function kerja(perintah, arg) {
  try { await invoke(perintah, arg); await muatSuara(false); } catch (e) { pesan(String(e)); }
}

function tampilKunci() {
  const jam = (d) => d.toDateString() === new Date().toDateString()
    ? d.toLocaleTimeString('id-ID', {timeStyle: 'short'}) : d.toLocaleString('id-ID', {dateStyle: 'short', timeStyle: 'short'});
  $('#kunci').replaceChildren(...info.kunci.map((k, i) => el('li', {},
    el('input', {value: k.nama, placeholder: 'Nama key', ariaLabel: `Nama key ${k.akhir}`,
      onchange: (e) => kerja('ubah_kunci', {id, i, aksi: 'nama', nama: e.target.value})}),
    el('code', {textContent: `••••${k.akhir}`}),
    el('button', {textContent: '↑', title: 'Naikkan', ariaLabel: `Naikkan key ${k.akhir}`, disabled: !i, onclick: () => kerja('ubah_kunci', {id, i, aksi: 'naik'})}),
    el('button', {textContent: 'Hapus', onclick: (e) => {
      if (e.target.textContent === 'Hapus') { e.target.textContent = 'Yakin hapus?'; return; }
      kerja('ubah_kunci', {id, i, aksi: 'hapus'});
    }}),
    ...(k.habis.length ? [el('small', {textContent: `Habis: ${k.habis.map((h) => `${h.nama.replace('gemini-', '')} (pulih ${jam(new Date(h.sampai * 1000))})`).join(' · ')}`})] : []))));
  if (!info.kunci.length) $('#kunci').append(el('li', {textContent: 'Belum ada key. Hanya diperlukan untuk suara Gemini.'}));
}

function tampilModel() {
  $('#model').replaceChildren(...info.model.map((m, i) => el('li', {},
    el('label', {}, el('input', {type: 'checkbox', checked: !cfg.model_mati.includes(m), onchange: (e) => {
      cfg.model_mati = e.target.checked ? cfg.model_mati.filter((x) => x !== m) : [...cfg.model_mati, m];
      simpanCfg();
    }}), ` ${m}`),
    el('button', {textContent: '↑', title: 'Naikkan', ariaLabel: `Naikkan ${m}`, disabled: !i, onclick: () => {
      [info.model[i - 1], info.model[i]] = [m, info.model[i - 1]];
      cfg.model_urut = [...info.model]; simpanCfg(); tampilModel();
    }}))));
}

function aturSibuk(v) {
  sibuk = v; $('#batal').hidden = !v; if (!v) $('#maju').textContent = ''; hitung();
}

let barisLog = [], bagianLog = '';
const NAMA_LOG = {suara: 'Suara', video: 'Video', deskripsi: 'Deskripsi', cerita: 'Cerita', render: 'Render'};
const lama = (ms) => { const d = Math.round(ms / 1000); return d < 60 ? `${d} detik` : `${Math.floor(d / 60)} menit ${d % 60} detik`; };
// satu proses = baris MULAI lalu SELESAI atau GAGAL beserta lamanya; galat tetap diteruskan ke pemanggil
async function proses(nama, bagian, kerja) {
  const t = Date.now(); catat(`▶ MULAI ${nama}`, bagian);
  try { const h = await kerja(); catat(`✔ SELESAI ${nama} (${lama(Date.now() - t)})`, bagian); return h; }
  catch (e) { catat(`✖ GAGAL ${nama} (${lama(Date.now() - t)}): ${e}`, bagian); throw e; }
}
// baris progres: hanya saat tahap atau kelipatan 10% berubah, supaya Log tidak banjir
const tahapTerakhir = {};
let mulaiSuara = 0;
function catatMaju(bagian, ket, i, n, tambahan = '') {
  const persen = n ? Math.floor(i * 100 / n) : 0;
  const kunci = `${ket}|${Math.floor(persen / 10)}`;
  if (tahapTerakhir[bagian] === kunci) return;
  tahapTerakhir[bagian] = kunci;
  catat(`… ${persen}% ${ket}${tambahan}`, bagian);
}
function tampilLog() {
  const p = $('#isilog');
  p.textContent = barisLog.filter((x) => !bagianLog || x.bagian === bagianLog).map((x) => x.teks).join('\n');
  p.scrollTop = p.scrollHeight;
}
function catat(t, bagian = 'suara') {
  barisLog = [...barisLog, {bagian, teks: `${new Date().toLocaleTimeString('id-ID')}  [${NAMA_LOG[bagian]}] ${t}`}].slice(-1000);
  tampilLog();
}
for (const b of document.querySelectorAll('#tablog button')) b.onclick = () => {
  bagianLog = b.dataset.bagian;
  for (const x of document.querySelectorAll('#tablog button')) x.ariaPressed = x === b;
  tampilLog();
};

const TAB = {tabbaca: 'teks', tabsuara: 'suara', tabvideo: 'video', tabdaftar: 'daftarvideo', tabcerita: 'cerita', tabatur: 'atur'};
function pindah(tab) {
  for (const [t, panel] of Object.entries(TAB)) { $('#' + t).ariaPressed = t === tab; $('#' + panel).hidden = t !== tab; }
  $('#isi').scrollTop = 0;
}

for (const t of Object.keys(TAB)) $('#' + t).onclick = () => { pindah(t); bukaTab(t); };
$('#tombollog').onclick = () => { $('#log').hidden = !$('#log').hidden; };
$('#tutuplog').onclick = () => { $('#log').hidden = true; };
$('#bersihlog').onclick = () => { barisLog = barisLog.filter((x) => bagianLog && x.bagian !== bagianLog); tampilLog(); };
$('#pilihsuara').onchange = (e) => { if (cfg) { cfg.suara = e.target.value; simpanCfg(); } };
$('#kecepatan').onchange = (e) => {
  if (!cfg) return;
  cfg.kecepatan = Math.max(-50, Math.min(50, Math.round(+e.target.value) || 0));
  e.target.value = cfg.kecepatan; simpanCfg();
};
for (const k of CENTANG) $('#' + k).onchange = (e) => { if (cfg) { cfg[k] = e.target.checked; simpanCfg(); } };
$('#tambah').onsubmit = async (e) => {
  e.preventDefault();
  const kunci = $('#kuncibaru').value.trim();
  if (!kunci) return;
  const ket = (t) => { $('#ketkunci').textContent = t; };
  ket('Menyimpan…');
  try {
    const n = await invoke('tambah_kunci', {kunci});
    $('#kuncibaru').value = '';
    await muatSuara(false);
    ket(!n ? 'Key itu sudah ada di daftar.' : `${n} key ditambahkan.${sibuk ? ' Dipakai mulai proses berikutnya.' : ''}`);
  } catch (err) { ket(String(err)); }
};
$('#simpankamus').onclick = async () => {
  try { await invoke('simpan_kamus', {id, teks: $('#kamus').value}); pesan('Kamus disimpan.'); catat('Kamus disimpan.'); } catch (e) { pesan(String(e)); }
};
$('#buat').onclick = async () => {
  const stems = terpilih();
  aturSibuk(true);
  pesan('Sedang dibuat. Anda boleh tetap membaca.'); mulaiSuara = Date.now(); catat(`▶ MULAI membuat suara untuk ${stems.length} bab.`);
  try { await invoke('buat_mp3', {id, stems}); lepasCentang(stems); } catch (e) { aturSibuk(false); pesan(String(e)); }
};
$('#batal').onclick = () => { invoke('batal_mp3'); $('#maju').textContent = 'Membatalkan…'; };

listen('log', (e) => catat(e.payload));
listen('log-video', (e) => catat(e.payload, 'video'));
listen('log-desk', (e) => catat(e.payload, 'deskripsi'));
listen('log-cerita', (e) => catat(e.payload, 'cerita'));
listen('suara', (e) => {
  const m = e.payload;
  $('#maju').textContent = `Bab ${m.i} dari ${m.n}`;
  const b = bar.get(m.stem);
  if (m.id !== id || !b) return;
  if (m.status === 'mp3') {
    // bab yang dilewati tetap memakai suara lamanya
    if (b.status !== 'mp3' || $('#buat_ulang').checked) b.suara = cfg?.suara;
    b.status = 'mp3';
    b.tombol.querySelector('small').textContent = tandaBab(b);
  } else {
    b.tombol.querySelector('small').textContent = m.status === 'proses' ? 'membuat…' : 'gagal';
  }
});
listen('suara-selesai', (e) => {
  if (mulaiSuara) { catat(`${e.payload ? '✖ BERHENTI' : '✔ SELESAI'} membuat suara (${lama(Date.now() - mulaiSuara)})`); mulaiSuara = 0; }
  const akhir = e.payload ? `Proses dibatalkan. ${e.payload}` : 'Selesai. Rinciannya ada di Log.';
  aturSibuk(false); pesan(akhir); muatSuara(false).then(() => pesan(akhir));
});
