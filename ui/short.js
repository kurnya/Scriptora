// Tab Video di halaman Cerita: video pendek buatan luar aplikasi beserta captionnya, dikelompokkan per bab.
let pakaiShort = false, lihatShortTerbit = false, shortBab = '', gulirShort = 0;
const volumeShortTerbuka = new Set();
const PLATFORM = [['youtube', 'YouTube'], ['tiktok', 'TikTok']];
// sudah publish = dicentang di kedua platform, sama seperti aturan video panjang
const terbitShort = (v) => PLATFORM.every(([k]) => v.unggah?.[k]);
// bab "sudah publish" = punya video, dan semuanya sudah dicentang di kedua platform
const babTerbit = (daftar) => new Set(daftar.map((v) => v.stem).filter((s) => daftar.every((v) => v.stem !== s || terbitShort(v))));
// status caption per video, di luar kartu supaya tidak hilang saat daftar digambar ulang
const statusCaption = {};
const hentikanShort = () => document.querySelectorAll('#kartushort video, #videobab video, #videorender').forEach((v) => v.pause());

function pilihJenis(short) {
  pakaiShort = short; shortBab = ''; halamanCerita = '';
  hentikanShort();
  $('#pesanshort').textContent = '';
  tampilCerita();
}

async function bukaShort(stem) {
  if (!shortBab) gulirShort = $('#isi').scrollTop;
  shortBab = stem;
  hentikanShort();
  $('#pesanshort').textContent = '';
  await muatShort();
  $('#isi').scrollTop = stem ? 0 : gulirShort;
}

async function muatShort() {
  const untuk = id;
  try {
    const daftar = await invoke('daftar_short', {id: untuk});
    if (untuk !== id || $('#short').hidden) return;
    const perBab = new Map();
    for (const v of daftar) perBab.set(v.stem, [...(perBab.get(v.stem) || []), v]);
    $('#jeniscerita').hidden = $('#saringshort').hidden = Boolean(shortBab);
    if (shortBab) {
      const video = perBab.get(shortBab) || [];
      $('#kartushort').replaceChildren(
        el('p', {className: 'balik'}, el('button', {textContent: '‹ Daftar bab', onclick: () => bukaShort('')})),
        el('div', {className: 'kepalav'}, el('h2', {textContent: bar.get(shortBab)?.judul || shortBab}),
          el('button', {textContent: 'Tambah video short…', onclick: () => tambahShort(untuk, shortBab)})),
        ...(video.length ? video.map((v) => kartuShort(untuk, v)) : [el('p', {textContent: 'Bab ini belum punya video.'})]));
      return;
    }
    const terbit = babTerbit(daftar), terbitBab = (b) => terbit.has(b.stem);
    const semua = babCerita(), sudah = semua.filter(terbitBab).length;
    for (const [s, ya, nama, n] of [['#shortbelum', false, 'Belum publish', semua.length - sudah], ['#shortsudah', true, 'Sudah publish', sudah]]) {
      $(s).textContent = `${nama} (${n})`; $(s).setAttribute('aria-pressed', lihatShortTerbit === ya);
    }
    const grup = new Map();
    for (const b of semua.filter((x) => terbitBab(x) === lihatShortTerbit)) {
      if (!grup.has(b.vol)) grup.set(b.vol, []);
      grup.get(b.vol).push(b);
    }
    $('#kartushort').replaceChildren(...[...grup].map(([vol, isi]) => {
      const kunci = `${untuk}/${lihatShortTerbit}/${vol}`;
      const d = el('details', {className: 'kotak', open: grup.size === 1 || volumeShortTerbuka.has(kunci)},
        el('summary', {}, vol || 'Bab', el('small', {textContent: `${isi.length} bab · ${isi.filter((b) => perBab.has(b.stem)).length} ada video`})),
        ...isi.map((b) => {
          const video = perBab.get(b.stem);
          return el('button', {className: 'baris', title: b.judul, onclick: () => bukaShort(b.stem)},
            el('span', {className: 'jd', textContent: b.judul}),
            el('small', {textContent: video ? `${video.length} video · ${video.filter(terbitShort).length} publish` : 'belum ada video'}));
        }));
      d.ontoggle = () => { if (d.open) volumeShortTerbuka.add(kunci); else volumeShortTerbuka.delete(kunci); };
      return d;
    }));
    if (!grup.size) $('#kartushort').append(el('p', {textContent: lihatShortTerbit ? 'Belum ada bab yang videonya sudah dicentang di kedua platform.' : 'Semua bab sudah publish.'}));
  } catch (e) { $('#pesanshort').textContent = String(e); }
}

async function tambahShort(untuk, stem) {
  try {
    const pesan = await invoke('tambah_short', {id: untuk, stem});
    if (pesan) { $('#pesanshort').textContent = pesan; muatShort(); }
  } catch (e) { $('#pesanshort').textContent = String(e); }
}

async function putarShort(untuk, no, ket) {
  try {
    const pemutar = $('#videoshort');
    pemutar.src = window.__TAURI__.core.convertFileSrc(await invoke('putar_short', {id: untuk, no}));
    $('#audio').pause();
    $('#layarshort').showModal();
    await pemutar.play();
  } catch (e) { ket.textContent = String(e); }
}
$('#tutupshort').onclick = () => $('#layarshort').close();
// klik di luar video menutup; Esc sudah ditangani <dialog>
$('#layarshort').onclick = (e) => { if (e.target === e.currentTarget) e.currentTarget.close(); };
$('#layarshort').onclose = () => { const p = $('#videoshort'); p.pause(); p.removeAttribute('src'); p.load(); };

function kartuShort(untuk, v) {
  const ket = el('small', {role: 'status'});
  const pemutar = el('video', {controls: true, hidden: true});
  const simpanTeks = async (k, teks) => {
    try { await invoke('simpan_caption', {id: untuk, no: v.no, platform: k, teks}); ket.textContent = 'Tersimpan.'; } catch (e) { ket.textContent = String(e); }
  };
  // bukan <label>: klik pada teks label akan ikut menekan tombol Salin
  const bidang = (label, ambil, isian) => el('div', {className: 'bidang'},
    el('span', {className: 'kepala'}, label, el('button', {textContent: 'Salin', ariaLabel: `Salin ${label}`, onclick: async () => {
      try { await navigator.clipboard.writeText(ambil.value); ket.textContent = `${label} disalin.`; } catch (e) { ket.textContent = String(e); }
    }})), isian);
  const isian = {}; // [judul, deskripsi] per platform, dibaca saat tombol Upload ditekan
  const kotak = PLATFORM.map(([k, nama]) => {
    const teks = v.caption?.[k] || '';
    if (k !== 'youtube') {
      const isi = el('textarea', {rows: 11, value: teks, ariaLabel: `Caption ${nama} untuk ${v.judul}`});
      isi.onchange = () => simpanTeks(k, isi.value);
      isian[k] = [{value: ''}, isi];
      return [bidang(`Caption ${nama}`, isi, isi)];
    }
    // YouTube punya isian judul dan deskripsi sendiri; disimpan sebagai satu teks, baris pertama = judul
    const [pertama, ...sisa] = teks.split('\n');
    const judul = el('input', {value: pertama, maxLength: 100, ariaLabel: `Judul YouTube untuk ${v.judul}`});
    const desk = el('textarea', {rows: 7, value: sisa.join('\n').replace(/^\n+/, ''), ariaLabel: `Deskripsi YouTube untuk ${v.judul}`});
    isian[k] = [judul, desk];
    judul.onchange = desk.onchange = () => simpanTeks(k, `${judul.value}\n\n${desk.value}`);
    return [bidang('Judul YouTube', judul, judul), bidang('Deskripsi YouTube', desk, desk)];
  });
  // lingkaran ala story: cuplikan videonya, diklik membuka pemutar
  const mini = el('video', {muted: true, preload: 'metadata', tabIndex: -1});
  invoke('putar_short', {id: untuk, no: v.no})
    .then((jalur) => { mini.src = `${window.__TAURI__.core.convertFileSrc(jalur)}#t=0.1`; })
    .catch((e) => { ket.textContent = String(e); });
  const bulat = el('button', {className: 'bulat', title: 'Putar video', ariaLabel: `Putar ${v.file}`, onclick: () => putarShort(untuk, v.no, ket)}, mini);
  const kunci = `${untuk}/${v.no}`, menulis = statusCaption[kunci] === 'Menulis caption…';
  ket.textContent = statusCaption[kunci] || '';
  const buat = el('button', {textContent: v.caption ? 'Buat ulang caption' : 'Buat caption', disabled: menulis, onclick: async () => {
    buat.disabled = true; ket.textContent = statusCaption[kunci] = 'Menulis caption…';
    try {
      await proses(`caption video ${v.no}`, 'deskripsi', () => invoke('buat_caption', {id: untuk, no: v.no}));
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
    return el('label', {className: k === 'youtube' ? 'yt' : 'tt'}, c, ' Sudah diunggah');
  });
  // sama seperti video panjang: salin lokasi video, buka halaman upload, lalu centang
  const unggah = PLATFORM.map(([k, nama], i) => el('button', {textContent: `Upload ke ${nama}`, onclick: async () => {
    try {
      const jalur = await invoke('putar_short', {id: untuk, no: v.no});
      const [judul, desk] = isian[k];
      const playlist = k === 'youtube' ? await namaPlaylist(untuk, 'SHORT', v.stem) : '';
      ket.textContent = await salinUnggah(k === 'tiktok', jalur, judul.value, desk.value, playlist);
      if (k === 'youtube' && !playlist) ket.textContent += ' Playlist tidak dipilihkan: isi singkatan novel di Pengaturan.';
      await invoke('buka_unggah', {tiktok: k === 'tiktok'});
      // kartunya tidak digambar ulang, supaya caption masih bisa disalin
      await invoke('tandai_short', {id: untuk, no: v.no, platform: k, sudah: true});
      centang[i].querySelector('input').checked = true;
    } catch (e) { ket.textContent = String(e); }
  }}));
  return el('div', {className: 'kotak'},
    el('div', {className: 'kepalav'}, bulat, el('b', {textContent: v.file.split('/').pop()}), buat),
    ket,
    el('div', {className: 'duakolom'}, ...PLATFORM.map(([, nama], i) => el('section', {ariaLabel: nama},
      el('h3', {textContent: nama}), el('div', {className: 'unggah'}, unggah[i], centang[i]), ...kotak[i]))));
}

$('#jeniscerita-teks').onclick = () => pilihJenis(false);
$('#jeniscerita-video').onclick = () => pilihJenis(true);
$('#shortbelum').onclick = () => { lihatShortTerbit = false; muatShort(); };
$('#shortsudah').onclick = () => { lihatShortTerbit = true; muatShort(); };
document.querySelectorAll('.tab button').forEach((b) => b.addEventListener('click', hentikanShort));
