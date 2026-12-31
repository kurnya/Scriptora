// node uji_latar.js
const assert = require('assert');
const tujuan = require('./latar.js');
const studio = {url: 'blob:https://aistudio.google.com/abc', mime: 'audio/wav', filename: 'audio.wav'};
assert.equal(tujuan(studio, 'Ch 12/Bagian 2'), 'Scriptora/Ch 12/Ch 12 Bagian 2.wav');
assert.equal(tujuan({url: 'data:audio/wav;base64,AA', mime: 'audio/wav', filename: 'a.wav'}, '../x: y.'), 'Scriptora/x y.wav');
assert.equal(tujuan(studio, ''), null);
assert.equal(tujuan({...studio, url: 'https://lain.example/a.wav'}, 'Ch 1'), null);
assert.equal(tujuan({...studio, mime: 'image/png', filename: 'a.png'}, 'Ch 1'), null);
const audio = 'https://aistudio.google.com/generate-speech';
const tab = [{id: 1, url: audio, lastAccessed: 1}, {id: 2, url: audio, lastAccessed: 5},
  {id: 3, url: 'https://aistudio.google.com/prompts/new_chat', lastAccessed: 9}, {id: 4, url: audio, lastAccessed: 10}];
assert.equal(tujuan.pilihTab(tab, 4).id, 2);
assert.equal(tujuan.pilihTab([tab[2], tab[3]], 4), undefined);
assert.ok(tujuan.videoScriptora('D:\\App\\Scriptora\\data\\Novel\\video\\Short\\a.mp4'));
for (const j of ['C:\\Users\\x\\rahasia.txt', 'C:\\lain\\a.mp4', 'D:\\p\\video\\..\\..\\a.mp4', undefined]) assert.ok(!tujuan.videoScriptora(j), j);
assert.deepEqual(tujuan.pecahTagar('Halo #fyp #हिन्दी_2, C# saja'), ['Halo ', '#fyp', ' ', '#हिन्दी_2', ', C# saja']);
assert.equal(tujuan.rapiNama('[SHORT] LOTM  Volume 1 : Clown '), tujuan.rapiNama('[short] lotm volume 1: clown'));
assert.match(tujuan.kabar(studio, 'Ch 1/Bagian 1'), /Downloads\/Scriptora\/Ch 1\/Ch 1 Bagian 1\.wav$/);
assert.match(tujuan.kabar(studio, ''), /belum diisi/);
assert.match(tujuan.kabar({...studio, url: 'https://lain.example/a.wav'}, 'Ch 1'), /tidak dikenali \(https:\/\/lain/);
const terisolasi = {url: 'blob:null/083a04bf', mime: 'audio/wav', filename: 'Generated Audio.wav'};
assert.equal(tujuan(terisolasi, 'Ch 1/Bagian 1', true), 'Scriptora/Ch 1/Ch 1 Bagian 1.wav');
assert.equal(tujuan(terisolasi, 'Ch 1/Bagian 1', false), null);
tujuan.batasi(new Promise(() => {}), 10, 'mengisi teks')
  .then(() => assert.fail('harus ditolak'), (e) => assert.match(e.message, /mengisi teks/))
  .then(async () => assert.equal(await tujuan.batasi(Promise.resolve(1), 1000, 'x'), 1))
  .then(() => console.log('uji_latar OK'));
