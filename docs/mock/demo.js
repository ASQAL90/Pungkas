/* Recorded interface simulation.
 *
 * The page drives the same mock in docs/mock/index.html through DOM events.
 * Nothing here is part of the app; the recording is labelled as a simulation.
 */
(function () {
  "use strict";

  var stage = document.getElementById("stage");
  var app = document.getElementById("app");
  var cursor = document.getElementById("cursor");
  var ring = document.getElementById("clickRing");
  var title = document.getElementById("title");
  var body = document.getElementById("body");
  var stepNo = document.getElementById("stepNo");
  var chapter = document.getElementById("chapter");
  var chapterList = document.getElementById("chapters");
  var endcard = document.getElementById("endcard");

  var chapters = ["Papan", "Timer", "Pindah", "Tema", "Selesai", "Riwayat", "Data", "Bantuan"];
  var scenes = [
    {
      chapter: 0,
      title: "Delapan slot, empat kotak prioritas.",
      body: "Semua baris kelihatan tanpa scroll. Isi yang penting dulu, sisanya masuk antrian."
    },
    {
      chapter: 1,
      title: "Isi tugas, pilih durasi, tekan mulai.",
      body: "Timer fokus jalan. DND ikut menyala, jadi notifikasi lain tunggu di luar."
    },
    {
      chapter: 2,
      title: "Satu timer saja. Mau pindah?",
      body: "Pungkas tanya dulu sebelum fokus yang lain dipotong. Pilihan tetap di tangan kamu."
    },
    {
      chapter: 3,
      title: "Terang atau gelap, meja atau lengkung.",
      body: "Dua latar dengan versi terang dan gelap. Semua ikon tetap satu warna."
    },
    {
      chapter: 4,
      title: "Timer habis. Konfirmasi dulu.",
      body: "Tekan sekali untuk bersiap, sekali lagi untuk mengakhiri. Baru masuk riwayat."
    },
    {
      chapter: 5,
      title: "Riwayat: filter, salin, ekspor.",
      body: "Pilih tanggal di kalender, lalu salin atau simpan CSV lewat dialog Windows."
    },
    {
      chapter: 6,
      title: "Startup, pembaruan, dan data lokal.",
      body: "Semua pengaturan ada di satu tempat. Hapus riwayat minta konfirmasi dulu."
    },
    {
      chapter: 7,
      title: "Bantuan, filosofi, dan kredit.",
      body: "Cara pakai singkat, alasan di balik PUNGKAS, dan kontak yang bisa diklik."
    }
  ];

  chapters.forEach(function (name, index) {
    var item = document.createElement("li");
    item.innerHTML = "<span>" + String(index + 1).padStart(2, "0") + "</span><span>" + name + "</span>";
    chapterList.appendChild(item);
  });

  function sleep(ms) { return new Promise(function (resolve) { setTimeout(resolve, ms); }); }

  function setScene(index) {
    var scene = scenes[index];
    if (!scene) return;
    stepNo.textContent = String(index + 1).padStart(2, "0");
    chapter.textContent = chapters[scene.chapter];
    title.textContent = scene.title;
    body.textContent = scene.body;
    title.classList.remove("fade");
    body.classList.remove("fade");
    void title.offsetWidth;
    title.classList.add("fade");
    body.classList.add("fade");
    Array.prototype.forEach.call(chapterList.children, function (item, i) {
      item.classList.toggle("on", i === scene.chapter);
    });
  }

  function doc() { return app.contentDocument; }
  function win() { return app.contentWindow; }

  function point(element) {
    var rect = element.getBoundingClientRect();
    var frame = app.getBoundingClientRect();
    return {
      x: frame.left + rect.left + rect.width / 2,
      y: frame.top + rect.top + rect.height / 2
    };
  }

  async function move(element, wait) {
    var p = point(element);
    cursor.style.transform = "translate(" + (p.x - 2) + "px," + (p.y - 2) + "px)";
    await sleep(wait == null ? 480 : wait);
  }

  async function click(element, wait) {
    if (!element) throw new Error("demo: element not found");
    try { element.scrollIntoView({ block: "center", inline: "center" }); } catch (e) { /* ignore */ }
    await sleep(220);
    var p = point(element);
    cursor.style.transform = "translate(" + (p.x - 2) + "px," + (p.y - 2) + "px)";
    await sleep(430);
    ring.style.left = (p.x - 14) + "px";
    ring.style.top = (p.y - 14) + "px";
    ring.classList.remove("go");
    void ring.offsetWidth;
    ring.classList.add("go");
    element.click();
    await sleep(wait == null ? 420 : wait);
  }

  async function type(element, text, delay) {
    element.focus();
    element.value = "";
    element.dispatchEvent(new Event("input", { bubbles: true }));
    for (var i = 0; i < text.length; i++) {
      element.value += text.charAt(i);
      element.dispatchEvent(new Event("input", { bubbles: true }));
      await sleep(delay == null ? 52 : delay);
    }
    element.blur();
    await sleep(260);
  }

  function q(selector) { return doc().querySelector(selector); }
  function byId(id) { return doc().getElementById(id); }

  async function waitForFrame() {
    if (app.contentDocument && app.contentDocument.readyState === "complete") return;
    await new Promise(function (resolve) { app.addEventListener("load", resolve, { once: true }); });
  }

  async function start() {
    try {
      await waitForFrame();
      var d = doc();
      var w = win();
      for (var tries = 0; tries < 100 && !w.__pungkasDemo; tries++) await sleep(50);
      if (!w.__pungkasDemo) throw new Error("demo: mock API missing");

      // A fresh board and history make every recording repeatable.
      w.__pungkasDemo.reset();
      w.__pungkasDemo.setTheme("light");
      w.__pungkasDemo.setBackground("desk");
      w.__pungkasDemo.setTask(1, "Balas email klien", 30);
      w.__pungkasDemo.setTask(2, "Rencana minggu depan", 45);
      w.__pungkasDemo.setTask(3, "Baca proposal", 30);
      w.__pungkasDemo.setTask(4, "Delegasi: faktur", 30);
      w.__pungkasDemo.setTask(5, "Rapikan catatan", 30);

      var now = Date.now();
      var H = 60 * 60 * 1000;
      w.__pungkasDemo.setHistory([
        { title: "Rapat tim", planned: 45, focused: 45, at: now - 2 * H },
        { title: "Perbaiki bug login", planned: 60, focused: 38, at: now - 5 * H },
        { title: "Tulis dokumentasi", planned: 30, focused: 30, at: now - 26 * H },
        { title: "Review desain", planned: 45, focused: 22, at: now - 30 * H },
        { title: "Susun anggaran", planned: 60, focused: 60, at: now - 74 * H }
      ]);

      setScene(0);
      await sleep(2600);

      setScene(1);
      await sleep(500);
      var taskInput = q('.row[data-i="0"] .task');
      await click(taskInput, 260);
      await type(taskInput, "Laporan bulanan", 50);
      await click(q('.row[data-i="0"] .go'), 700);
      await sleep(2600);

      setScene(2);
      await sleep(500);
      await click(q('.row[data-i="1"] .go'), 900);
      await sleep(500);
      await click(q('[data-action="switchcancel"]'), 700);
      await sleep(1500);

      setScene(3);
      await sleep(500);
      await click(q('.row[data-i="0"] .go'), 600);
      await click(byId("themeBtn"), 900);
      await click(byId("bgBtn"), 1100);
      await sleep(1300);

      setScene(4);
      await sleep(500);
      await click(q('.row[data-i="0"] .go'), 900);
      await sleep(900);
      w.__pungkasDemo.expireTimer();
      await sleep(1000);
      await click(q('[data-action="confirm"]'), 700);
      await click(q('[data-action="confirm"]'), 950);
      await sleep(1900);

      setScene(5);
      await sleep(500);
      await click(byId("historyBtn"), 1000);
      await click(q('[data-hist="cal"]'), 900);
      await sleep(500);
      var marked = q('.calday.has:not(.today)');
      if (marked) await click(marked, 1000);
      await click(q('[data-hist="copy"]'), 900);
      await click(q('[data-hist="export"]'), 800);
      await sleep(400);
      await click(byId("saveOk"), 1000);
      await sleep(1300);

      setScene(6);
      await sleep(500);
      await click(byId("ovClose"), 800);
      await click(byId("settingsBtn"), 1000);
      await click(q('[data-set="check"]'), 1900);
      await click(q('[data-set="clear-cache"]'), 900);
      await click(q('[data-set="clear-history"]'), 1500);
      await click(q('.setfoot [data-set="close"]'), 800);

      setScene(7);
      await sleep(500);
      await click(byId("helpBtn"), 900);
      await click(q('[data-tab="philosophy"]'), 1700);
      await click(q('[data-tab="credits"]'), 2600);
      await click(byId("ovClose"), 700);

      await sleep(700);
      endcard.classList.add("on");
      await sleep(1300);
      window.__demoDone = true;
    } catch (error) {
      window.__demoError = String(error && error.stack ? error.stack : error);
      window.__demoDone = true;
    }
  }

  window.__demoReady = true;
  window.__demoStart = start;
})();
