# Mock antarmuka

`index.html` adalah tiruan antarmuka Pungkas 0.1.0 untuk melihat tata letak,
warna, dan alur menu tanpa menjalankan `pungkas.exe`. Isinya bukan aplikasi
asli: tombol dan penyimpanan hanya bekerja di browser.

`demo.html` membungkus mock itu menjadi panggung 1280×720 untuk video simulasi.
Teks di kanan dan kursor digambar oleh `demo.js`; aplikasi di dalam iframe tetap
mock yang sama.

## Render video

Butuh Node, Playwright, dan ffmpeg. Dari akar repo:

```sh
npm install playwright@1.49.1 --no-save --no-package-lock
npx playwright install chromium
node scripts/demo/record.mjs
```

Hasilnya di `out/`: MP4, poster JPG, dan GIF pendek. Workflow
`.github/workflows/demo.yml` menjalankan urutan yang sama di GitHub Actions.

Video itu diberi label **simulasi antarmuka** karena direkam dari mock, bukan
dari aplikasi Windows asli. Tangkapan layar asli tetap perlu diambil di PC
Windows.
