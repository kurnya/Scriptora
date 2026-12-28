// Tab Short di Daftar video: video pendek buatan luar aplikasi beserta captionnya.
let pakaiShort = false, lihatShortTerbit = false, shortDibuka = null;
const PLATFORM = [['youtube', 'YouTube'], ['tiktok', 'TikTok']];
// sudah publish = dicentang di kedua platform, sama seperti aturan video panjang
const terbitShort = (v) => PLATFORM.every(([k]) => v.unggah?.[k]);
// status caption per video, di luar kartu supaya tidak hilang saat daftar digambar ulang
const statusCaption = {};
const hentikanShort = () => document.querySelectorAll('#kartushort video').forEach((v) => v.pause());

function tampilJenis() {
  $('#jenispanjang').setAttribute('aria-pressed', !pakaiShort); $('#jenisshort').setAttribute('aria-pressed', pakaiShort);
  for (const s of ['#saringvideo', '#kartuvideo']) $(s).hidden = pakaiShort;
  shortDibuka = null; // selalu mulai dari daftar, sama seperti video panjang
  $('#short').hidden = !pakaiShort;
  hentikanShort();
  if (pakaiShort) muatShort();
}

async function muatShort() {
  const untuk = id;
  try {
    const daftar = await invoke('daftar_short', {id: untuk});
    if (untuk !== id || $('#short').hidden) return;
    const dibuka = daftar.find((v) => v.no === shortDibuka);
    $('#kepaladaftar').hidden = $('#kepalashort').hidden = Boolean(dibuka);
    if (dibuka) {
      const balik = el('button', {textContent: '‹ Semua short', onclick: () => { shortDibuka = null; $('#pesanshort').textContent = ''; muatShort(); }});
      $('#kartushort').replaceChildren(el('p', {className: 'balik'}, balik), kartuShort(untuk, dibuka));
      return;
    }
    const arah = ingat('urutvideo') === 'baru' ? -1 : 1;
    const isi = daftar.map((v, i) => ({...v, urut: i + 1})).filter((v) => terbitShort(v) === lihatShortTerbit).sort((a, b) => arah * (a.urut - b.urut));
    const sudah = daftar.filter(terbitShort).length;
    for (const [s, ya, nama, n] of [['#shortbelum', false, 'Belum publish', daftar.length - sudah], ['#shortsudah', true, 'Sudah publish', sudah]]) {
      $(s).textContent = `${nama} (${n})`; $(s).setAttribute('aria-pressed', lihatShortTerbit === ya);
    }
    $('#kartushort').replaceChildren(...isi.map(barisShort));
    if (!isi.length) $('#kartushort').append(el('p', {textContent: !daftar.length ? 'Belum ada video short.' : lihatShortTerbit ? 'Belum ada yang dicentang di kedua platform.' : 'Semua video short sudah publish.'}));
  } catch (e) { $('#pesanshort').textContent = String(e); }
}

// satu baris di daftar, bentuknya sama dengan daftar video panjang
function barisShort(v) {
  const ikon = [['youtube', 'YouTube', 'yticon.webp'], ['tiktok', 'TikTok', 'tiktokicon.webp']].filter(([k]) => v.unggah?.[k])
    .map(([, nama, src]) => el('img', {className: 'lencana', src, alt: `Sudah di ${nama}`, title: `Sudah di ${nama}`}));
  return el('button', {className: 'kartuv', onclick: () => { shortDibuka = v.no; $('#pesanshort').textContent = ''; muatShort(); $('#isi').scrollTop = 0; }},
    el('b', {className: 'nomor', textContent: v.urut, ariaLabel: `Short ${v.urut}`}),
    el('span', {className: 'isiv'}, el('span', {textContent: v.judul}), el('small', {textContent: `${v.file}${v.caption ? ' · ada caption' : ''}`})),
    ...ikon);
}

function kartuShort(untuk, v) {
  const ket = el('small', {role: 'status'});
  const pemutar = el('video', {controls: true, hidden: true});
  const tombolSalin = (nama, ambil) => el('button', {textContent: `Salin ${nama}`, onclick: async () => {
    try { await navigator.clipboard.writeText(ambil()); ket.textContent = `${nama} disalin.`; } catch (e) { ket.textContent = String(e); }
  }});
  const simpanTeks = async (k, teks) => {
    try { await invoke('simpan_caption', {id: untuk, no: v.no, platform: k, teks}); ket.textContent = 'Tersimpan.'; } catch (e) { ket.textContent = String(e); }
  };
  const kotak = PLATFORM.flatMap(([k, nama]) => {
    const teks = v.caption?.[k] || '';
    const bidang = (label, isian) => el('label', {className: 'tegak'}, label, isian, tombolSalin(label, () => isian.value));
    if (k !== 'youtube') {
      const isi = el('textarea', {rows: 5, value: teks, ariaLabel: `Caption ${nama} untuk ${v.judul}`});
      isi.onchange = () => simpanTeks(k, isi.value);
      return [bidang(nama, isi)];
    }
    // YouTube punya isian judul dan deskripsi sendiri; disimpan sebagai satu teks, baris pertama = judul
    const [pertama, ...sisa] = teks.split('\n');
    const judul = el('input', {value: pertama, maxLength: 100, ariaLabel: `Judul YouTube untuk ${v.judul}`});
    const desk = el('textarea', {rows: 6, value: sisa.join('\n').replace(/^\n+/, ''), ariaLabel: `Deskripsi YouTube untuk ${v.judul}`});
    judul.onchange = desk.onchange = () => simpanTeks(k, `${judul.value}\n\n${desk.value}`);
    return [bidang('Judul YouTube', judul), bidang('Deskripsi YouTube', desk)];
  });
  const putar = el('button', {textContent: 'Putar', onclick: async () => {
    try {
      pemutar.src = window.__TAURI__.core.convertFileSrc(await invoke('putar_short', {id: untuk, no: v.no}));
      pemutar.hidden = false; $('#audio').pause(); await pemutar.play();
    } catch (e) { ket.textContent = String(e); }
  }});
  const kunci = `${untuk}/${v.no}`, menulis = statusCaption[kunci] === 'Menulis caption…';
  ket.textContent = statusCaption[kunci] || '';
  const buat = el('button', {textContent: v.caption ? 'Buat ulang caption' : 'Buat caption', disabled: menulis, onclick: async () => {
    buat.disabled = true; ket.textContent = statusCaption[kunci] = 'Menulis caption…';
    try {
      await invoke('buat_caption', {id: untuk, no: v.no});
      statusCaption[kunci] = 'Caption jadi.';
    } catch (e) { statusCaption[kunci] = String(e); }
    if (untuk === id) muatShort();
  }});
  const centang = PLATFORM.map(([k, nama]) => {
    const c = el('input', {type: 'checkbox', checked: Boolean(v.unggah?.[k])});
    c.onchange = async () => {
      try { await invoke('tandai_short', {id: untuk, no: v.no, platform: k, sudah: c.checked}); $('#pesanshort').textContent = 'Tersimpan.'; muatShort(); }
      catch (e) { c.checked = !c.checked; ket.textContent = String(e); }
    };
    return el('label', {className: k === 'youtube' ? 'yt' : 'tt'}, c, ` Sudah di ${nama}`);
  });
  // sama seperti video panjang: salin lokasi video, buka halaman upload, lalu centang
  const unggah = PLATFORM.map(([k, nama], i) => el('button', {textContent: `Upload ke ${nama}`, onclick: async () => {
    try {
      const jalur = await invoke('putar_short', {id: untuk, no: v.no});
      let pesan = 'Lokasi video tersalin. Di halaman upload: Pilih file, Ctrl+V, Enter.';
      try { await navigator.clipboard.writeText(jalur); } catch { pesan = `Gagal menyalin. Salin sendiri: ${jalur}`; }
      ket.textContent = pesan;
      await invoke('buka_unggah', {tiktok: k === 'tiktok'});
      // kartunya tidak digambar ulang, supaya caption masih bisa disalin
      await invoke('tandai_short', {id: untuk, no: v.no, platform: k, sudah: true});
      centang[i].querySelector('input').checked = true;
    } catch (e) { ket.textContent = String(e); }
  }}));
  return el('div', {className: 'kotak'}, el('h2', {textContent: v.judul}), el('small', {textContent: v.file}),
    el('p', {className: 'tombol'}, putar, buat), el('p', {className: 'tombol'}, ...unggah), pemutar, el('p', {}, ket), el('p', {className: 'unggah'}, ...centang), ...kotak);
}

$('#jenispanjang').onclick = () => { pakaiShort = false; tampilJenis(); };
$('#jenisshort').onclick = () => { pakaiShort = true; tampilJenis(); };
$('#urutvideo').addEventListener('change', () => { if (pakaiShort) muatShort(); });
$('#shortbelum').onclick = () => { lihatShortTerbit = false; muatShort(); };
$('#shortsudah').onclick = () => { lihatShortTerbit = true; muatShort(); };
$('#tambahshort').onclick = async () => {
  if (!aktif) { $('#pesanshort').textContent = 'Klik satu bab di daftar kiri dulu.'; return; }
  try {
    const pesan = await invoke('tambah_short', {id, stem: aktif});
    if (pesan) { $('#pesanshort').textContent = pesan; lihatShortTerbit = false; muatShort(); }
  } catch (e) { $('#pesanshort').textContent = String(e); }
};
document.querySelectorAll('.tab button').forEach((b) => b.addEventListener('click', hentikanShort));
