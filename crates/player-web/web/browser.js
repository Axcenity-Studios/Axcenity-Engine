// What the web player needs from the browser beyond a canvas: the data
// folder kept between visits, sound and the pointer lock after a click.

// --- The data folder, kept in IndexedDB -----------------------------------
//
// The player tells the page of every file it writes or removes in its data
// folder (saves, settings, the player's identity) through
// `axcenity.keepFile` and `axcenity.forgetFile`. Changes are written to
// IndexedDB a second after the last one, and at once when the tab is
// hidden or closed. Each page's folder on a site has its own database, as
// itch.io serves every game from one site.

const DATABASE = `axcenity-data:${new URL('.', location.href).pathname}`;
const STORE = 'files';
const waiting = new Map(); // path -> bytes, or null once removed
let timer = 0;
let database = null;

function open() {
  if (!('indexedDB' in self)) return Promise.resolve(null);
  return new Promise((resolve) => {
    const request = indexedDB.open(DATABASE, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE);
    request.onsuccess = () => resolve(request.result);
    // Private windows and some file:// pages have no IndexedDB: the game
    // plays, and its saves last until the page closes.
    request.onerror = () => {
      console.warn('[page] saves can\u2019t be kept in this browser:', request.error);
      resolve(null);
    };
  });
}

/** The files kept last time, as `[path, bytes]` pairs. */
export async function keptFiles() {
  database = await open();
  if (!database) return [];
  return new Promise((resolve) => {
    const store = database.transaction(STORE).objectStore(STORE);
    const keys = store.getAllKeys();
    const values = store.getAll();
    values.onsuccess = () => resolve(keys.result.map((path, i) => [path, values.result[i]]));
    values.onerror = () => resolve([]);
  });
}

function write() {
  timer = 0;
  if (!database || waiting.size === 0) return;
  const store = database.transaction(STORE, 'readwrite').objectStore(STORE);
  for (const [path, bytes] of waiting) {
    if (bytes) store.put(bytes, path);
    else store.delete(path);
  }
  waiting.clear();
}

function later() {
  if (!timer) timer = setTimeout(write, 1000);
}

self.axcenity = {
  // `bytes` is a view of the engine's memory: copied before it changes.
  keepFile(path, bytes) { waiting.set(path, bytes.slice()); later(); },
  forgetFile(path) { waiting.set(path, null); later(); },
};

// The player writes its saves when the tab is hidden (it hears that too),
// so this waits a moment for them.
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'hidden') setTimeout(write, 0);
});
addEventListener('pagehide', write);

// --- Sound ------------------------------------------------------------------
//
// Browsers start a page's sound only after a click or key press. The audio
// library may make its AudioContext a moment after the Play click, so every
// context made is resumed on the next click or key press if it's waiting.

const contexts = [];
for (const name of ['AudioContext', 'webkitAudioContext']) {
  const Original = self[name];
  if (!Original) continue;
  self[name] = class extends Original {
    constructor(...args) { super(...args); contexts.push(this); }
  };
}

function wakeSound() {
  for (const context of contexts) {
    if (context.state === 'suspended') context.resume().catch(() => {});
  }
}

// --- Pointer lock -----------------------------------------------------------
//
// A game that looks around with the mouse locks the pointer, which browsers
// allow only on a click, and Esc lets go of it. So the page remembers that
// the game wants it, and locks it again on the next click in the game.

let wantsLock = false;
const request = HTMLCanvasElement.prototype.requestPointerLock;
HTMLCanvasElement.prototype.requestPointerLock = function (...args) {
  wantsLock = true;
  // Refused without a click: the click below asks again.
  const asked = request.apply(this, args);
  if (asked && asked.catch) asked.catch(() => {});
  return asked;
};
const exit = Document.prototype.exitPointerLock;
Document.prototype.exitPointerLock = function (...args) {
  wantsLock = false;
  return exit.apply(this, args);
};

function onInput(event) {
  wakeSound();
  const canvas = event.target instanceof HTMLCanvasElement ? event.target : null;
  if (!canvas) return;
  // Keys go to the game's canvas.
  if (document.activeElement !== canvas) canvas.focus();
  if (event.type === 'pointerdown' && wantsLock && document.pointerLockElement !== canvas) {
    const asked = request.call(canvas);
    if (asked && asked.catch) asked.catch(() => {});
  }
}

addEventListener('pointerdown', onInput, true);
addEventListener('keydown', onInput, true);
addEventListener('touchend', wakeSound, true);
