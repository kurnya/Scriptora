// Mengisi halaman Audio AI Studio dari JSON yang disalin Scriptora. Tidak pernah menekan Run.
// Bergantung pada nama elemen halaman Google; kalau Google mengubahnya, pesan galat menyebut bagian yang hilang.
// dicatat sebelum halaman sempat mengubah alamatnya
const otomatis = location.hash === '#scriptora';
// nama bagian yang diisi di tab ini; latar.js memakainya untuk menamai unduhan
let nama = '';
// yang dipakai adalah tab yang terakhir diklik, jadi dua tab AI Studio tidak tertukar
const catatNama = () => chrome.storage.local.set({nama});
const tunggu = (ms) => new Promise((r) => setTimeout(r, ms));
async function cari(fungsi, apa) {
  for (let i = 0; i < 60; i++) {
    const e = fungsi();
    if (e) return e;
    await tunggu(100);
  }
  throw new Error(`Tidak menemukan ${apa} di halaman.`);
}
const semuaBlok = () => [...document.querySelectorAll('ms-speech-block')];
const tombolTeks = (teks) => [...document.querySelectorAll('button, [role=button]')].find((b) => b.textContent.includes(teks));
function ketik(kolom, teks) {
  Object.getOwnPropertyDescriptor(Object.getPrototypeOf(kolom), 'value').set.call(kolom, teks);
  kolom.dispatchEvent(new Event('input', {bubbles: true}));
  kolom.dispatchEvent(new Event('change', {bubbles: true}));
}

async function aturJumlah(n) {
  if (!semuaBlok().length) (await cari(() => tombolTeks('Create new dialog'), 'tombol "Create new dialog"')).click();
  await cari(() => semuaBlok().length, 'blok bicara');
  while (semuaBlok().length > n) {
    const sebelum = semuaBlok().length;
    semuaBlok().at(-1).querySelector('button[aria-label="Delete speech block"]').click();
    await cari(() => semuaBlok().length < sebelum, 'hasil hapus blok');
  }
  while (semuaBlok().length < n) {
    const sebelum = semuaBlok().length;
    (await cari(() => tombolTeks('Add speech block'), 'tombol "Add speech block"')).click();
    await cari(() => semuaBlok().length > sebelum, 'blok baru');
  }
}

const terpakai = (blok, nama) => blok.querySelector('.voice-chip-label').textContent.trim().toLowerCase().endsWith(`- ${nama.toLowerCase()}`);

async function pilihSuara(blok, nama) {
  if (terpakai(blok, nama)) return;
  blok.querySelector('button.voice-chip').click();
  const kolom = await cari(() => document.querySelector('input[placeholder^="Search"][placeholder*="voices"]'), 'kotak cari suara');
  ketik(kolom, nama);
  try {
    (await cari(() => [...document.querySelectorAll('button.voice-card-content')]
      .find((b) => b.getAttribute('aria-label')?.replace(/ \(current\)$/i, '').toLowerCase() === nama.toLowerCase()), `suara "${nama}"`)).click();
    await tunggu(400);
  } finally {
    document.querySelector('button[aria-label="Close panel"]')?.click();
    await cari(() => !document.querySelector('button[aria-label="Close panel"]'), 'panel suara tertutup');
  }
}

async function isiGaya(blok, gaya) {
  blok.querySelector('button[aria-label="Style"]').click();
  const kolom = await cari(() => document.querySelector('.daikon-custom-style-container textarea'), 'kotak style');
  // diisi terlalu cepat, halaman belum menyimpannya
  await tunggu(500);
  kolom.focus();
  ketik(kolom, gaya);
  await tunggu(300);
  document.querySelector('.cdk-overlay-backdrop')?.click();
  await cari(() => !document.querySelector('.daikon-custom-style-container'), 'menu style tertutup');
}

async function isiAIStudio(data) {
  if (data?.scriptora !== 1 || !data.blok?.length) throw new Error('Salin dulu satu bagian dari Scriptora (tombol "Salin untuk AI Studio").');
  // dicatat dari awal: kalau satu suara atau gaya gagal dan dibetulkan manual, unduhannya tetap bernama
  nama = data.nama || '';
  await catatNama();
  await aturJumlah(data.blok.length);
  for (const [i, b] of data.blok.entries()) {
    // kosong: biarkan suara bawaan AI Studio
    if (b.suara) await pilihSuara(semuaBlok()[i], b.suara);
    await isiGaya(semuaBlok()[i], b.gaya);
    ketik(semuaBlok()[i].querySelector('textarea[aria-label="Speech block text"]'), b.teks);
  }
  // pembicara AI Studio bergantian sendiri; pastikan tiap blok benar-benar memakai suaranya
  await tunggu(300);
  const salah = data.blok.map((b, i) => !b.suara || terpakai(semuaBlok()[i], b.suara) ? 0 : i + 1).filter(Boolean);
  const tanpaGaya = data.blok.map((b, i) => semuaBlok()[i].querySelector('button[aria-label="Style"] .chip-label').textContent.trim() === 'Style' ? i + 1 : 0).filter(Boolean);
  if (tanpaGaya.length) throw new Error(`Style blok ${tanpaGaya.join(', ')} belum terisi, periksa sebelum Run.`);
  if (salah.length) throw new Error(`Suara blok ${salah.join(', ')} belum sesuai, periksa sebelum Run.`);
  return `${data.blok.length} blok terisi. Periksa, lalu tekan Run.`;
}

function pasang() {
  for (const e of ['pointerdown', 'keydown']) document.addEventListener(e, catatNama, true);
  const kotak = document.createElement('div');
  kotak.style.cssText = 'position:fixed;left:50%;top:12px;transform:translateX(-50%);z-index:999;display:flex;gap:10px;align-items:center;font:13px sans-serif';
  const pesan = document.createElement('span');
  pesan.setAttribute('role', 'status');
  pesan.style.cssText = 'background:#202124;color:#fff;padding:6px 10px;border-radius:8px;max-width:420px';
  pesan.hidden = true;
  const tombol = document.createElement('button');
  tombol.textContent = 'Isi dari Scriptora';
  tombol.style.cssText = 'background:#4f6f60;color:#fff;border:0;border-radius:999px;padding:8px 18px;cursor:pointer;font:inherit;white-space:nowrap';
  const bacaSalinan = async () => {
    try { return JSON.parse(await navigator.clipboard.readText()); } catch { return null; }
  };
  const jalankan = async (data) => {
    tombol.disabled = true; pesan.hidden = false; pesan.textContent = 'Mengisi…';
    try {
      pesan.textContent = await isiAIStudio(data);
    } catch (e) { pesan.textContent = e.message; }
    tombol.disabled = false;
    // pesannya hilang sendiri supaya tidak menutupi halaman
    const isi = pesan.textContent;
    setTimeout(() => { if (pesan.textContent === isi) pesan.hidden = true; }, 8000);
  };
  tombol.onclick = async () => jalankan(await bacaSalinan());
  // bagian yang dioper dari tab baru (lihat latar.js); ditolak kalau tab ini sedang mengisi
  chrome.runtime.onMessage.addListener((data, _, balas) => {
    if (data.kabar) { pesan.hidden = false; pesan.textContent = data.kabar; return balas(true); }
    if (tombol.disabled) return balas(false);
    balas(true);
    jalankan(data);
  });
  kotak.append(tombol, pesan);
  document.body.append(kotak);
  // AI Studio berpindah halaman tanpa memuat ulang, jadi tombolnya mengikuti alamat
  const tampil = () => { kotak.style.display = location.pathname.includes('generate-speech') ? 'flex' : 'none'; };
  tampil();
  setInterval(tampil, 1000);
  if (otomatis) {
    history.replaceState(null, '', location.pathname);
    // tunggu halamannya selesai tampil sebelum mengisi
    (async () => {
      // kalau sudah ada tab Audio yang terbuka, bagiannya dikirim ke sana dan tab ini ditutup
      const data = await bacaSalinan();
      if (data?.scriptora === 1 && await chrome.runtime.sendMessage(data).catch(() => false)) return;
      for (let i = 0; i < 300 && !semuaBlok().length && !tombolTeks('Create new dialog'); i++) await tunggu(100);
      tombol.click();
    })();
  }
}
if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', pasang); else pasang();
